pub mod ctr;
pub mod twl;

#[derive(PartialEq, Eq)]
pub enum TitleFamily {
    Ctr,
    Ntr,
    Twl,
    Agb,
    Other,
}

impl TitleFamily {
    pub fn for_title_id(title_id: u64) -> Self {
        match title_id >> 32 {
            // This *also* includes VC GBA games, which are Ctr apps
            0x00040000 => Self::Ctr,
            // All DS cart images
            0x00030000 => Self::Ntr,
            0x00030004 => Self::Twl,
            // GBA cart images
            0x00020000 => Self::Agb,
            // Anything else
            _ => Self::Other,
        }
    }

    pub fn apply(&self, title_id: u64) -> u64 {
        let with_fam = |f| f | (title_id & 0x00000000_FFFFFFFF);

        match self {
            TitleFamily::Ctr => with_fam(0x00040000_00000000),
            TitleFamily::Ntr => with_fam(0x00030000_00000000),
            TitleFamily::Twl => with_fam(0x00030004_00000000),
            TitleFamily::Agb => with_fam(0x00020000_00000000),
            _ => unreachable!("invalid TitleFamily variant will never be applied"),
        }
    }
}
