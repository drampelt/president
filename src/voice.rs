// Keep each recording's ID and path together. Both players use these same bytes.
macro_rules! recordings {
    ($($line:ident => $file:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Line { $($line),+ }

        pub const CLIPS: &[&[u8]] = &[
            $(include_bytes!(concat!("../assets/voice/", $file, ".wav"))),+
        ];
    };
}

recordings! {
    Eight => "eight",
    Revolution => "revolution",
    Jack => "jack",
    Reversal => "reversal",
    President => "president",
    Winner => "winner",
    Fallen => "fallen",
    Downfall => "downfall",
    Out => "out",
    Second => "second",
    Third => "third",
    Fourth => "fourth",
    Fifth => "fifth",
    Sixth => "sixth",
    Seventh => "seventh",
}

impl Line {
    pub fn placement(place: usize) -> Self {
        match place {
            1 => Self::Second,
            2 => Self::Third,
            3 => Self::Fourth,
            4 => Self::Fifth,
            5 => Self::Sixth,
            6 => Self::Seventh,
            _ => Self::Out,
        }
    }
}
