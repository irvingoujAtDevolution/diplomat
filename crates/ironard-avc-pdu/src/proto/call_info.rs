use alloc::string::String;

// Call Info Message Protobuf Schema
//
// syntax = "proto2";
//
// package call_info;
//
// message CallInfoBlob {
//   required uint32 callId = 1;
//   required uint32 clientVersion = 2;
//   required string deviceType = 3;
//   required string frameworkVersion = 4;
//   required string osVersion = 5;
//   optional string deviceName = 6;
//   optional string audioDeviceUID = 7;
// }

#[derive(Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct CallInfoBlob {
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "1"))]
    pub call_id: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "2"))]
    pub client_version: u32,
    #[cfg_attr(feature = "protobuf", prost(string, required, tag = "3"))]
    pub device_type: String,
    #[cfg_attr(feature = "protobuf", prost(string, required, tag = "4"))]
    pub framework_version: String,
    #[cfg_attr(feature = "protobuf", prost(string, required, tag = "5"))]
    pub os_version: String,
    #[cfg_attr(feature = "protobuf", prost(string, optional, tag = "6"))]
    pub device_name: Option<String>,
    #[cfg_attr(feature = "protobuf", prost(string, optional, tag = "7"))]
    pub audio_device_uid: Option<String>,
}

impl CallInfoBlob {
    /// Constructs and returns a [`CallInfoBlob`] with values extracted from a real session.
    pub fn predefined() -> Self {
        // The values are extracted from a real MacBook laptop.
        // The ARD server accepts it as is, so there is no reason to set it to something different.
        CallInfoBlob {
            call_id: 0,
            client_version: 1,
            device_type: String::from("MacBookAir10,1"),
            framework_version: String::from("2055.64.1.5.1"),
            os_version: String::from("24A335"),
            device_name: None,
            audio_device_uid: None,
        }
    }

    #[cfg(feature = "protobuf")]
    /// Encodes the [`CallInfoBlob`].
    pub fn encode_proto(&self) -> Vec<u8> {
        use prost::Message as _;

        self.encode_to_vec()
    }
}
