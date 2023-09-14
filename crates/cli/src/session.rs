use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Context};
use image::codecs::png::PngEncoder;
use image::{ColorType, EncodableLayout, ImageBuffer, ImageEncoder, Rgb};
use ironard_pdu::{ArdAutoFrameUpdate, ArdDisplayInfo, ArdDisplayInfo2, EncodingSetArd, EncodingTypeArd};
use ironvnc::pdu::client::{FramebufferUpdateRequest, SetEncodings};
use ironvnc::pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc::pdu::encoding::{
    EncodingSet, EncodingSetRfc6143, EncodingType, EncodingTypeRfc6143, Rectangle as RawRectangle,
};
use ironvnc::pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc::pdu::{Error, ErrorContext, PduDecode};
use ironvnc::session::client::GenericAuthIdentity;
use ironvnc::session::decoder::{decoder, ImageEncoding};
use ironvnc::session::security_handshake::TransportUpgradeType;
use ironvnc_graphics::raw::RawDecoder;
use ironvnc_graphics::{Color, Framebuffer, PixelsDecoder, Rectangle};
use ironvnc_session_async::connector::{
    receive_server_message, send_client_message, ConnectionResult, ConnectionState,
};
use ironvnc_session_async::framed::Framed;
use ironvnc_session_async::transport::{ErasedReadWrite, Ra2Stream};
use tokio::fs;
use tokio::io::{AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::time::sleep;

pub type ImgBuff = ImageBuffer<Rgb<u8>, Vec<u8>>;

#[instrument]
pub async fn start(
    host: String,
    port: u16,
    auth_identity: GenericAuthIdentity,
    encodings: Vec<ImageEncoding>,
    frames_dir: PathBuf,
) -> anyhow::Result<()> {
    info!("Connecting to server...");

    let mut stream = TcpStream::connect((host, port))
        .await
        .context("Couldn't connect to host using TCP")?;
    let mut connector = ironvnc::session::client::ClientConnector::from_auth_identity(auth_identity);

    info!("TCP connection established");

    let connection_state = ironvnc_session_async::connector::connect(&mut stream, &mut connector)
        .await
        .context("VNC connection sequence failed")?;

    let (result, transport) = match connection_state {
        ConnectionState::Connected(result) => (result, Box::new(stream) as ErasedReadWrite),
        ConnectionState::TransportUpgrade => {
            let upgrade_type = connector
                .transport_upgrade_type()
                .expect("If state is TransportUpgrade, we has to have transport upgrade type set");

            let mut new_transport = match upgrade_type {
                TransportUpgradeType::TLS => unimplemented!(), // TODO: Add TLS upgrade here when we add an authentication type that requires it
                TransportUpgradeType::RA2(ref mut context) => {
                    let context = context
                        .take()
                        .ok_or(anyhow!("RA2 context is missed. Can't do transport upgrade"))?;

                    Box::new(Ra2Stream::new(stream, context)) as ErasedReadWrite
                }
            };

            debug!(?upgrade_type, "Upgraded transport");
            connector.mark_transport_as_upgraded();

            // drive connection sequence again
            let connection_state = ironvnc_session_async::connector::connect(&mut new_transport, &mut connector)
                .await
                .context("VNC connection sequence failed")?;

            match connection_state {
                ConnectionState::Connected(result) => (result, new_transport),
                ConnectionState::TransportUpgrade => {
                    return Err(anyhow!("Transport upgrade is still required after transport upgrade"))
                }
            }
        }
    };

    info!(%result.version, %result.security, "Connection sequence ended");

    info!("Start final (active) stage");
    info!("Allowed encodings: {:?}", encodings);

    Runner::new(result, encodings, frames_dir, transport)?.run().await
}

struct Runner {
    context: MandatoryServerMessageContext,
    server_name: String,
    framebuffer: Arc<Mutex<Framebuffer>>,

    frames_dir: PathBuf,
    frame_seq: usize,

    decoders: HashMap<ImageEncoding, Box<dyn PixelsDecoder>>,
    reader: Framed<ReadHalf<ErasedReadWrite>>,
    writer: Framed<WriteHalf<ErasedReadWrite>>,
}

impl Runner {
    fn new(
        connection_result: ConnectionResult,
        encodings: Vec<ImageEncoding>,
        frames_dir: PathBuf,
        transport: ErasedReadWrite,
    ) -> anyhow::Result<Self> {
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

        let mut decoders: HashMap<ImageEncoding, Box<dyn PixelsDecoder>> = HashMap::with_capacity(encodings.len());
        for encoding_type in encodings.iter() {
            let decoder = decoder(
                *encoding_type,
                server_init.pixel_format.clone(),
                usize::from(server_init.framebuffer_width),
                usize::from(server_init.framebuffer_height),
            )
            .context("Failed to create a decoder")?;
            decoders.insert(*encoding_type, decoder);
        }

        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.7.1
        //= type=implication
        //# All RFB clients must be able
        //# to handle pixel data in this raw encoding, and RFB servers should
        //# only produce raw encoding unless the client specifically asks for
        //# some other encoding type.
        let _ = decoders
            .entry(ImageEncoding::Raw)
            .or_insert(Box::new(RawDecoder::new(server_init.pixel_format.clone())));

        let (reader, writer) = tokio::io::split(transport);
        Ok(Self {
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
        })
    }

    async fn run(&mut self) -> anyhow::Result<()> {
        // set supported encodings in order to avoid unwanted ones in the framebuffer updates
        let mut encodings = self
            .decoders
            .keys()
            .cloned()
            .map(EncodingType::from)
            .collect::<Vec<EncodingType>>();
        // if we have MVS encoding type, we have to send that we support DISPLAY_INFO_ID and DISPLAY_INFO_ID2 as well
        // to get MVS Partial updates
        if encodings.contains(&EncodingType::MVS) {
            encodings.extend_from_slice(&[EncodingType::DISPLAY_INFO_ID, EncodingType::DISPLAY_INFO_ID2]);
        }

        send_client_message(&mut self.writer, SetEncodings { encodings }).await?;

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

    async fn process_server_message(
        &mut self,
        server_message: MandatoryServerMessage<'static, EncodingSetIron>,
    ) -> anyhow::Result<()> {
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
                    let encoding_type = EncodingSetIron::raw_encoding_type(encoding.encoding_type);
                    match encoding_type {
                        EncodingType::RAW | EncodingType::ZLIB | EncodingType::MVS => {
                            let image_encoding = ImageEncoding::try_from(encoding_type)
                                .context("Failed to convert ImageEncoding from EncodingType")?;

                            let mut rectangle = Rectangle::init(x_position, y_position, width, height, Color::DARK);

                            let decoder = self.decoders.get_mut(&image_encoding).ok_or_else(|| {
                                anyhow::Error::new(io::Error::new(
                                    io::ErrorKind::InvalidInput,
                                    format!("Got unexpected encoding type: {:?}", encoding.encoding_type),
                                ))
                            })?;

                            let mut framebuffer = self.framebuffer.lock().await;
                            debug!("Processing {width}x{height} rectangle(x pos: {x_position}, y pos: {y_position})");
                            decoder.decode(encoding.encoding_data.as_bytes(), &framebuffer, &mut rectangle)?;

                            framebuffer.apply(&rectangle)?;
                        }
                        EncodingType::DISPLAY_INFO_ID => {
                            let mut data = ReadCursor::new(encoding.encoding_data.as_bytes());
                            let display_info = ArdDisplayInfo::decode_cursor(&mut data)?;
                            info!(?display_info);
                        }
                        EncodingType::DISPLAY_INFO_ID2 => {
                            let mut data = ReadCursor::new(encoding.encoding_data.as_bytes());
                            let display_info2 = ArdDisplayInfo2::decode_cursor(&mut data)?;
                            info!(?display_info2);

                            // we have to send ArdAutoFrameUpdate after receiving DISPLAY_INFO_ID2 to get MVS Partial tile updates
                            let auto_frame_buffer_update = ArdAutoFrameUpdate {
                                enabled: true,
                                interval: 0,
                                x_pos: 0,
                                y_pos: 0,
                                width,
                                height,
                            };

                            send_client_message(&mut self.writer, auto_frame_buffer_update)
                                .await
                                .context("Failed to send ArdAutoFrameUpdate")?;
                        }
                        other => warn!("Can't parse unknown encoding type: {other:?}"),
                    }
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

        Ok(())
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
            // TODO: Add an option to specify encoding quality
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

// TODO: create a macro for easier `EncodingSet`s combining
// TODO: Refactor `EncodingSetIron` when we come up with better design for composing encodings
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingTypeIron {
    Rfc6143Encoding(EncodingTypeRfc6143),
    ArdEncoding(EncodingTypeArd),
}

impl TryFrom<EncodingType> for EncodingTypeIron {
    type Error = Error;

    fn try_from(value: EncodingType) -> Result<Self, Self::Error> {
        match (EncodingTypeRfc6143::try_from(value), EncodingTypeArd::try_from(value)) {
            (Ok(vnc), Ok(_)) => Ok(EncodingTypeIron::Rfc6143Encoding(vnc)), // should never happen
            (Ok(vnc), Err(_)) => Ok(EncodingTypeIron::Rfc6143Encoding(vnc)),
            (Err(_), Ok(ard)) => Ok(EncodingTypeIron::ArdEncoding(ard)),
            (Err(_), Err(_)) => Err(Error::Other {
                context: ErrorContext::new("Encoding type is not supported"),
            }),
        }
    }
}

impl From<EncodingTypeIron> for EncodingType {
    fn from(value: EncodingTypeIron) -> Self {
        match value {
            EncodingTypeIron::Rfc6143Encoding(vnc) => vnc.into(),
            EncodingTypeIron::ArdEncoding(ard) => ard.into(),
        }
    }
}

#[derive(Debug)]
struct EncodingSetIron {}

impl EncodingSet for EncodingSetIron {
    type Type = EncodingTypeIron;

    fn write_data(encoding_type: EncodingTypeIron, data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::write_data(vnc, data, dst),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::write_data(ard, data, dst),
        }
    }

    fn read_data<'r>(
        encoding_type: EncodingTypeIron,
        context: &ironvnc::pdu::encoding::Context<'_>,
        src: &mut ReadCursor<'r>,
    ) -> Result<&'r [u8], Error> {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::read_data(vnc, context, src),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::read_data(ard, context, src),
        }
    }

    fn find_data_length(
        encoding_type: EncodingTypeIron,
        context: &ironvnc::pdu::encoding::Context<'_>,
        src: &mut ReadCursor<'_>,
    ) -> Result<usize, Error> {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::find_data_length(vnc, context, src),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::find_data_length(ard, context, src),
        }
    }

    fn tag_length(encoding_type: Self::Type) -> usize {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::tag_length(vnc),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::tag_length(ard),
        }
    }

    fn raw_encoding_type(encoding_type: Self::Type) -> EncodingType {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::raw_encoding_type(vnc),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::raw_encoding_type(ard),
        }
    }
}
