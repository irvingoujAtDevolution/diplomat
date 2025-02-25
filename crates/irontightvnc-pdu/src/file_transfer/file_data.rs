use ironvnc_core::{IntoOwned, VncSlice};

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ModTime(pub u32);

impl ModTime {
    pub const SIZE: usize = 4;
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileData<'a> {
    FileContent(VncSlice<'a>),
    ModTime(ModTime),
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileData<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(2)? {
            0 => {
                let data_size = u.int_in_range(1..=usize::MAX)?;
                Ok(FileData::FileContent(VncSlice::from(u.bytes(data_size)?)))
            }
            1 => Ok(FileData::ModTime(u.arbitrary()?)),
            _ => unreachable!(),
        }
    }
}

impl IntoOwned for FileData<'_> {
    type Owned = FileData<'static>;

    fn into_owned(self) -> Self::Owned {
        match self {
            FileData::FileContent(data) => FileData::FileContent(data.into_owned()),
            FileData::ModTime(mod_time) => FileData::ModTime(mod_time),
        }
    }
}
