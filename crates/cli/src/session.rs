use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use image::codecs::png::PngEncoder;
use image::{ColorType, EncodableLayout, ImageBuffer, ImageEncoder, Rgb};
use ironvnc::pdu::client::{FramebufferUpdateRequest, SetEncodings};
use ironvnc::pdu::encoding::{EncodingType, Rectangle as RawRectangle};
use ironvnc::pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc::session::client::GenericAuthIdentity;
use ironvnc::session::decoder::{decoder, PixelsDecoder, RawDecoder};
use ironvnc::session::framebuffer::{Color, Framebuffer, Rectangle};
use ironvnc_session_async::connector::{receive_server_message, send_client_message, ConnectionResult};
use ironvnc_session_async::framed::Framed;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::time::sleep;

pub type ImgBuff = ImageBuffer<Rgb<u8>, Vec<u8>>;

#[instrument]
pub async fn start(
    host: String,
    port: u16,
    auth_identity: GenericAuthIdentity,
    encodings: Vec<EncodingType>,
    frames_dir: PathBuf,
) -> anyhow::Result<()> {
    info!("Connecting to server...");

    let mut stream = TcpStream::connect((host, port))
        .await
        .context("Couldn't connect to host using TCP")?;
    let connector = ironvnc::session::client::ClientConnector::from_auth_identity(auth_identity);

    info!("TCP connection established");

    let result = ironvnc_session_async::connector::connect(&mut stream, connector)
        .await
        .context("VNC connection sequence failed")?;

    info!(%result.version, %result.security, "Connection sequence ended");

    info!("Start final (active) stage");
    info!("Allowed encodings: {:?}", encodings);

    Runner::new(result, encodings, frames_dir, stream).run().await
}

struct Runner {
    context: MandatoryServerMessageContext,
    server_name: String,
    framebuffer: Arc<Mutex<Framebuffer>>,

    frames_dir: PathBuf,
    frame_seq: usize,

    decoders: HashMap<EncodingType, Box<dyn PixelsDecoder>>,
    reader: Framed<OwnedReadHalf>,
    writer: Framed<OwnedWriteHalf>,
}

impl Runner {
    fn new(
        connection_result: ConnectionResult,
        encodings: Vec<EncodingType>,
        frames_dir: PathBuf,
        stream: TcpStream,
    ) -> Self {
        let ConnectionResult {
            version: _,
            security: _,
            server_init,
        } = connection_result;

        let framebuffer = Arc::new(Mutex::new(Framebuffer::init(
            server_init.framebuffer_width,
            server_init.framebuffer_height,
            Color::DARK,
        )));

        let server_name = String::from_utf8_lossy(server_init.name.as_bytes()).to_string();

        let mut decoders: HashMap<EncodingType, Box<dyn PixelsDecoder>> = HashMap::with_capacity(encodings.len());
        encodings.iter().for_each(|encoding_type| {
            decoders.insert(
                *encoding_type,
                decoder(*encoding_type, server_init.pixel_format.clone()),
            );
        });

        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.7.1
        //= type=implication
        //# All RFB clients must be able
        //# to handle pixel data in this raw encoding, and RFB servers should
        //# only produce raw encoding unless the client specifically asks for
        //# some other encoding type.
        let _ = decoders
            .entry(EncodingType::Raw)
            .or_insert(Box::new(RawDecoder::new(server_init.pixel_format.clone())));
        let (reader, writer) = stream.into_split();
        Self {
            context: MandatoryServerMessageContext {
                pixel_format: server_init.pixel_format,
            },
            server_name,
            framebuffer,

            frames_dir,
            frame_seq: 0,

            decoders,
            reader: Framed::new(reader),
            writer: Framed::new(writer),
        }
    }

    async fn run(&mut self) -> anyhow::Result<()> {
        // set supported encodings in order to avoid unwanted ones in the framebuffer updates
        send_client_message(
            &mut self.writer,
            SetEncodings {
                encodings: self.decoders.keys().cloned().collect(),
            },
        )
        .await?;

        info!("Sent SetEncodings message.");

        {
            let framebuffer = self.framebuffer.lock().await;

            send_client_message(
                &mut self.writer,
                FramebufferUpdateRequest {
                    incremental: false,
                    x_position: 0,
                    y_position: 0,
                    width: framebuffer.width(),
                    height: framebuffer.height(),
                },
            )
            .await?;

            info!("Sent first FramebufferUpdateRequest message");
        }

        loop {
            let server_message = receive_server_message(&mut self.reader, &self.context).await?;
            self.process_server_message(server_message).await?;

            let framebuffer = self.framebuffer.lock().await;

            send_client_message(
                &mut self.writer,
                FramebufferUpdateRequest {
                    incremental: true,
                    x_position: 0,
                    y_position: 0,
                    width: framebuffer.width(),
                    height: framebuffer.height(),
                },
            )
            .await?;

            info!("Sent FramebufferUpdateRequest message");

            self.frame_seq += 1;

            sleep(Duration::from_millis(100)).await;
        }
    }

    async fn process_server_message(&mut self, server_message: MandatoryServerMessage<'static>) -> anyhow::Result<()> {
        match server_message {
            MandatoryServerMessage::FramebufferUpdate(framebuffer_update) => {
                info!("Got FramebufferUpdate server message");

                for rectangle in framebuffer_update.rectangles {
                    let RawRectangle {
                        x_position,
                        y_position,
                        width,
                        height,
                        encoding,
                    } = rectangle;

                    let mut rectangle = Rectangle::init(x_position, y_position, width, height, Color::DARK);

                    let decoder = self.decoders.get_mut(&encoding.encoding_type).ok_or_else(|| {
                        anyhow::Error::new(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("Got unexpected encoding type: {:?}", encoding.encoding_type),
                        ))
                    })?;

                    let mut framebuffer = self.framebuffer.lock().await;

                    decoder.decode(encoding.encoding_data.as_bytes(), &framebuffer, &mut rectangle)?;

                    framebuffer.apply(&rectangle)?;
                }

                tokio::spawn(save_framebuffer_as_image(
                    self.framebuffer.clone(),
                    self.frames_dir.clone(),
                    self.server_name.to_string(),
                    self.frame_seq,
                ));
            }
            message => info!("Got {:?}.", message),
        };

        anyhow::Result::Ok(())
    }
}

async fn save_framebuffer_as_image(
    framebuffer: Arc<Mutex<Framebuffer>>,
    mut frames_dir: PathBuf,
    server_name: String,
    frame_seq: usize,
) {
    let framebuffer = framebuffer.lock().await;

    let width = u32::from(framebuffer.width());
    let height = u32::from(framebuffer.height());

    let pixels = framebuffer
        .buffer()
        .iter()
        .flat_map(|color| {
            [
                color.red.try_into().unwrap(),
                color.green.try_into().unwrap(),
                color.blue.try_into().unwrap(),
            ]
        })
        .collect();

    let image = ImgBuff::from_vec(width, height, pixels).unwrap();

    let mut file_buf = Vec::new();
    if let Err(err) =
        // ColorType::Rgb8 is equivalent to BitDepth::Eight:
        // https://github.com/image-rs/image/blob/master/src/codecs/png.rs#L583
        //
        // BitDepth::Eight means 8 bits per sample:
        // https://github.com/image-rs/image-png/blob/master/src/common.rs#LL90C1-L90C1
        //
        // So the Rgb8 means 24 bits or 3 bytes per pixel and the framebuffer pixel will fit into it.
        PngEncoder::new(&mut file_buf).write_image(
            image.as_bytes(),
            image.width(),
            image.height(),
            ColorType::Rgb8,
        )
    {
        error!(?err, "Can not encode framebuffer as PNG image");
        return;
    };

    frames_dir.push(format!("{}_{}.png", server_name, frame_seq));

    let mut file = match fs::File::create(&frames_dir).await {
        Ok(file) => file,
        Err(err) => {
            error!(?err, ?frames_dir, "Can not create image file");
            return;
        }
    };

    if let Err(err) = file.write_all(&file_buf).await {
        error!(?err, "Can not write image data into a file");
    }
}
