use rodeo::board::PieceType;

use crate::observer::GameEvent;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voice {
    Rodeo,
    Backteller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Opening,
    Capture,
    RodeoLosesPiece,
    Check,
    Checkmate,
    RodeoInCheck,
    HumanBlunder,
    RodeoBlunder,
    Promotion,
    Timeout,
    Stalemate,
    Material,
    Backstory,
    French,
    Backteller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogueEntry {
    pub text: &'static str,
    pub voice: Voice,
    pub category: Category,
    pub priority: u8,
    pub accent: Option<&'static str>,
}

impl DialogueEntry {
    pub fn is_filler(&self) -> bool {
        matches!(self.category, Category::Backstory | Category::French)
    }

    pub fn is_opening(&self) -> bool {
        self.category == Category::Opening
    }
}

pub const PRIORITY_OPENING: u8 = 240;
pub const PRIORITY_CHECKMATE: u8 = 250;
pub const PRIORITY_TIMEOUT: u8 = 245;
pub const PRIORITY_CHECK: u8 = 210;
pub const PRIORITY_STALEMATE: u8 = 200;
pub const PRIORITY_CAPTURE: u8 = 190;
pub const PRIORITY_PROMOTION: u8 = 170;
pub const PRIORITY_BLUNDER: u8 = 160;
pub const PRIORITY_BACKTELLER: u8 = 40;
pub const PRIORITY_FILLER: u8 = 10;

const fn entry(
    text: &'static str,
    voice: Voice,
    category: Category,
    priority: u8,
    accent: Option<&'static str>,
) -> DialogueEntry {
    DialogueEntry {
        text,
        voice,
        category,
        priority,
        accent,
    }
}

const fn rodeo(text: &'static str, category: Category, priority: u8) -> DialogueEntry {
    entry(text, Voice::Rodeo, category, priority, None)
}

const fn backteller(text: &'static str) -> DialogueEntry {
    entry(
        text,
        Voice::Backteller,
        Category::Backteller,
        PRIORITY_BACKTELLER,
        None,
    )
}

pub static OPENING: [DialogueEntry; 3] = [
    rodeo(
        "Well, look who's here. I was getting bored.",
        Category::Opening,
        PRIORITY_OPENING,
    ),
    rodeo(
        "Looks like you have a questionable decision.",
        Category::Opening,
        PRIORITY_OPENING,
    ),
    entry(
        "But here and now, you must be p u n i s h e d!",
        Voice::Rodeo,
        Category::Opening,
        PRIORITY_OPENING,
        Some("p u n i s h e d"),
    ),
];

pub static CAPTURE_QUEEN: [DialogueEntry; 2] = [
    rodeo(
        "Your majesty has left the building.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
    rodeo(
        "Nine points. One funeral.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
];

pub static CAPTURE_BISHOP: [DialogueEntry; 2] = [
    rodeo(
        "A holy sacrifice. How touching.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
    rodeo(
        "Guess the sermon is over.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
];

pub static CAPTURE_ROOK: [DialogueEntry; 2] = [
    rodeo(
        "There goes your real estate.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
    rodeo(
        "Castle's under new management.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
];

pub static CAPTURE_KNIGHT: [DialogueEntry; 4] = [
    rodeo("Horsepower: zero.", Category::Capture, PRIORITY_CAPTURE),
    rodeo("Neigh.", Category::Capture, PRIORITY_CAPTURE),
    rodeo(
        "That horse owed me money.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
    rodeo("That's a Knight-mare.", Category::Capture, PRIORITY_CAPTURE),
];

pub static CAPTURE_PAWN: [DialogueEntry; 5] = [
    rodeo("One less employee.", Category::Capture, PRIORITY_CAPTURE),
    rodeo("Small claims court.", Category::Capture, PRIORITY_CAPTURE),
    rodeo(
        "He had a family. Probably.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
    rodeo(
        "The economy is doing great.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
    rodeo(
        "A little pawn sacrifice. Very little.",
        Category::Capture,
        PRIORITY_CAPTURE,
    ),
];

pub static CAPTURE_RODEO_LOSES: [DialogueEntry; 3] = [
    rodeo("Okay...", Category::RodeoLosesPiece, PRIORITY_CAPTURE),
    rodeo(
        "I can handle this.",
        Category::RodeoLosesPiece,
        PRIORITY_CAPTURE,
    ),
    rodeo("Not bad.", Category::RodeoLosesPiece, PRIORITY_CAPTURE),
];

pub static CHECK: [DialogueEntry; 3] = [
    rodeo("Your king looks nervous.", Category::Check, PRIORITY_CHECK),
    rodeo("Knock knock.", Category::Check, PRIORITY_CHECK),
    rodeo(
        "Is that your king? It looks exposed.",
        Category::Check,
        PRIORITY_CHECK,
    ),
];

pub static CHECKMATE_RODEO_WINS: [DialogueEntry; 2] = [
    rodeo(
        "It always ends like this...",
        Category::Checkmate,
        PRIORITY_CHECKMATE,
    ),
    rodeo(
        "Checkmate. Please collect your belongings.",
        Category::Checkmate,
        PRIORITY_CHECKMATE,
    ),
];

pub static CHECKMATE_FAST_RODEO_WINS: [DialogueEntry; 1] =
    [rodeo("IM HOWLING", Category::Checkmate, PRIORITY_CHECKMATE)];

pub static CHECKMATE_HUMAN_WINS: [DialogueEntry; 2] = [
    rodeo(
        "Well. That was inevitable.",
        Category::Checkmate,
        PRIORITY_CHECKMATE,
    ),
    rodeo(
        "Checkmate. Do try to remember the feeling.",
        Category::Checkmate,
        PRIORITY_CHECKMATE,
    ),
];

pub static RODEO_IN_CHECK: [DialogueEntry; 3] = [
    rodeo(
        "That's inconvenient.",
        Category::RodeoInCheck,
        PRIORITY_CHECK,
    ),
    rodeo(
        "A minor irritation.",
        Category::RodeoInCheck,
        PRIORITY_CHECK,
    ),
    rodeo("I noticed.", Category::RodeoInCheck, PRIORITY_CHECK),
];

pub static HUMAN_BLUNDER: [DialogueEntry; 3] = [
    rodeo(
        "I almost feel bad.",
        Category::HumanBlunder,
        PRIORITY_BLUNDER,
    ),
    rodeo(
        "That was... generous of you.",
        Category::HumanBlunder,
        PRIORITY_BLUNDER,
    ),
    rodeo(
        "A gift. I accept.",
        Category::HumanBlunder,
        PRIORITY_BLUNDER,
    ),
];

pub static RODEO_BLUNDER: [DialogueEntry; 3] = [
    rodeo(
        "We shall not discuss that.",
        Category::RodeoBlunder,
        PRIORITY_BLUNDER,
    ),
    rodeo(
        "A momentary lapse. Nothing more.",
        Category::RodeoBlunder,
        PRIORITY_BLUNDER,
    ),
    rodeo(
        "That did not happen.",
        Category::RodeoBlunder,
        PRIORITY_BLUNDER,
    ),
];

pub static PROMOTION: [DialogueEntry; 2] = [
    rodeo(
        "Well, that's an upgrade.",
        Category::Promotion,
        PRIORITY_PROMOTION,
    ),
    rodeo(
        "A pawn with ambition.",
        Category::Promotion,
        PRIORITY_PROMOTION,
    ),
];

pub static STALEMATE: [DialogueEntry; 2] = [
    rodeo(
        "A draw. How generous of you.",
        Category::Stalemate,
        PRIORITY_STALEMATE,
    ),
    rodeo(
        "No winner. How disappointing.",
        Category::Stalemate,
        PRIORITY_STALEMATE,
    ),
];

pub static TIMEOUT: [DialogueEntry; 3] = [
    rodeo("Time. How final.", Category::Timeout, PRIORITY_TIMEOUT),
    rodeo("The clock has spoken.", Category::Timeout, PRIORITY_TIMEOUT),
    rodeo(
        "You ran out of everything.",
        Category::Timeout,
        PRIORITY_TIMEOUT,
    ),
];

pub static MATERIAL: [DialogueEntry; 2] = [
    rodeo("A costly concession.", Category::Material, PRIORITY_BLUNDER),
    rodeo(
        "That piece will not be returning.",
        Category::Material,
        PRIORITY_BLUNDER,
    ),
];

pub static BACKSTORY: [DialogueEntry; 9] = [
    rodeo(
        "My first job was beating my own father. He was happier than me at the moment.",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "my mother is my fathers sun, how beautiful...",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "Nothing has just dropped.",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "I don't need a queen for my kingdom.",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "I once got kicked out of a chess club. Apparently, flipping the table is not a legal move.",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "My great-grandfather was a big man. Even I don't know just how big...",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "I had a pet fish. His name was Bishop. He died going straight.",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "I tried becoming a motivational speaker. My audience resigned.",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
    rodeo(
        "I used to have dreams. Then I discovered chess engines.",
        Category::Backstory,
        PRIORITY_FILLER,
    ),
];

pub static FRENCH: [DialogueEntry; 7] = [
    rodeo(
        "Bonjour. I don't speak French.",
        Category::French,
        PRIORITY_FILLER,
    ),
    rodeo(
        "Merci beaucoup. That's two words. I'm bilingual.",
        Category::French,
        PRIORITY_FILLER,
    ),
    rodeo(
        "Croissant. Anyway, where were we?",
        Category::French,
        PRIORITY_FILLER,
    ),
    rodeo(
        "Je suis... something. I forgot.",
        Category::French,
        PRIORITY_FILLER,
    ),
    rodeo(
        "Mon ami, the mitochondria is the powerhouse of the cell.",
        Category::French,
        PRIORITY_FILLER,
    ),
    rodeo(
        "C'est magnifique. I have no idea what that means.",
        Category::French,
        PRIORITY_FILLER,
    ),
    rodeo(
        "Pardon my French. Merde.",
        Category::French,
        PRIORITY_FILLER,
    ),
];

pub static BACKTELLER_CHECK: [DialogueEntry; 2] = [
    backteller("The king has nowhere comfortable to stand."),
    backteller("A line opens. The king feels it."),
];

pub static BACKTELLER_QUEEN: [DialogueEntry; 2] = [
    backteller("Something important has disappeared."),
    backteller("A queen falls. The board does not care whose."),
];

pub static BACKTELLER_MATERIAL: [DialogueEntry; 2] = [
    backteller("The balance has begun to shift."),
    backteller("Something of value has changed hands."),
];

pub static BACKTELLER_PROMOTION: [DialogueEntry; 1] =
    [backteller("A small thing becomes something more.")];

pub static BACKTELLER_CHECKMATE: [DialogueEntry; 1] = [backteller("The board falls silent.")];

pub static BACKTELLER_STALEMATE: [DialogueEntry; 1] =
    [backteller("Neither side can move. The game exhales.")];

pub static BACKTELLER_TIMEOUT: [DialogueEntry; 2] = [
    backteller("The clock has run out."),
    backteller("There is no more time to think."),
];

pub fn capture_lines(piece: PieceType) -> &'static [DialogueEntry] {
    match piece {
        PieceType::Queen => &CAPTURE_QUEEN,
        PieceType::Bishop => &CAPTURE_BISHOP,
        PieceType::Rook => &CAPTURE_ROOK,
        PieceType::Knight => &CAPTURE_KNIGHT,
        PieceType::Pawn => &CAPTURE_PAWN,
        PieceType::King => &CAPTURE_RODEO_LOSES,
    }
}

pub fn rodeo_lines(event: GameEvent) -> &'static [DialogueEntry] {
    match event {
        GameEvent::GameStarted
        | GameEvent::FirstCaptureBefore
        | GameEvent::FirstCaptureAfter
        | GameEvent::HumanLosesQueen
        | GameEvent::RodeoLosesQueen => &[],
        GameEvent::HumanInCheck => &CHECK,
        GameEvent::RodeoInCheck => &RODEO_IN_CHECK,
        GameEvent::HumanPieceCaptured(piece) => capture_lines(piece),
        GameEvent::RodeoPieceCaptured(_) => &CAPTURE_RODEO_LOSES,
        GameEvent::HumanBlunder => &HUMAN_BLUNDER,
        GameEvent::RodeoBlunder => &RODEO_BLUNDER,
        GameEvent::Promotion => &PROMOTION,
        GameEvent::CheckmateRodeoWins => &CHECKMATE_RODEO_WINS,
        GameEvent::FastCheckmateRodeoWins => &CHECKMATE_FAST_RODEO_WINS,
        GameEvent::CheckmateHumanWins => &CHECKMATE_HUMAN_WINS,
        GameEvent::Stalemate => &STALEMATE,
        GameEvent::TimeoutRodeoWins | GameEvent::TimeoutHumanWins => &TIMEOUT,
        GameEvent::MajorMaterialLoss => &MATERIAL,
    }
}

pub fn backteller_lines(event: GameEvent) -> &'static [DialogueEntry] {
    match event {
        GameEvent::HumanInCheck | GameEvent::RodeoInCheck => &BACKTELLER_CHECK,
        GameEvent::HumanPieceCaptured(PieceType::Queen)
        | GameEvent::RodeoPieceCaptured(PieceType::Queen) => &BACKTELLER_QUEEN,
        GameEvent::MajorMaterialLoss => &BACKTELLER_MATERIAL,
        GameEvent::Promotion => &BACKTELLER_PROMOTION,
        GameEvent::CheckmateRodeoWins
        | GameEvent::FastCheckmateRodeoWins
        | GameEvent::CheckmateHumanWins => &BACKTELLER_CHECKMATE,
        GameEvent::Stalemate => &BACKTELLER_STALEMATE,
        GameEvent::TimeoutRodeoWins | GameEvent::TimeoutHumanWins => &BACKTELLER_TIMEOUT,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_capture_piece_has_a_line() {
        for piece in [
            PieceType::Pawn,
            PieceType::Knight,
            PieceType::Bishop,
            PieceType::Rook,
            PieceType::Queen,
        ] {
            assert!(!capture_lines(piece).is_empty());
        }
    }

    #[test]
    fn the_required_opening_is_exact() {
        assert_eq!(OPENING.len(), 3);
        assert_eq!(
            OPENING[0].text,
            "Well, look who's here. I was getting bored."
        );
        assert_eq!(
            OPENING[1].text,
            "Looks like you have a questionable decision."
        );
        assert_eq!(
            OPENING[2].text,
            "But here and now, you must be p u n i s h e d!"
        );
        assert_eq!(OPENING[2].accent, Some("p u n i s h e d"));
    }

    #[test]
    fn filler_pools_have_the_expected_sizes() {
        assert_eq!(BACKSTORY.len(), 9);
        assert_eq!(FRENCH.len(), 7);
    }

    #[test]
    fn mother_line_follows_the_dad_line() {
        assert!(BACKSTORY[0].text.contains("my own father"));
        assert_eq!(
            BACKSTORY[1].text,
            "my mother is my fathers sun, how good..."
        );
    }

    #[test]
    fn signature_lines_are_in_the_pool() {
        let texts: Vec<&str> = BACKSTORY.iter().map(|line| line.text).collect();
        assert!(texts.contains(&"Nothing has just dropped."));
        assert!(texts.contains(&"I don't need a queen for my kingdom."));
    }

    #[test]
    fn fast_checkmate_line_is_im_howling() {
        let lines = rodeo_lines(GameEvent::FastCheckmateRodeoWins);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "IM HOWLING");
        assert_eq!(lines[0].category, Category::Checkmate);
    }

    #[test]
    fn queen_capture_has_the_required_lines() {
        let texts: Vec<&str> = CAPTURE_QUEEN.iter().map(|line| line.text).collect();
        assert_eq!(
            texts,
            vec![
                "Your majesty has left the building.",
                "Nine points. One funeral."
            ]
        );
    }
}
