use serde::{Deserialize, Serialize};

pub type CardId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Deck {
    Classic,
    Vengeance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Category {
    Number,
    Modifier,
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    Number(i32),
    Add(i32),
    Multiply2,
    Divide2,
    Action,
}

impl Behavior {
    pub fn category(self) -> Category {
        match self {
            Behavior::Number(_) => Category::Number,
            Behavior::Add(_) | Behavior::Multiply2 | Behavior::Divide2 => Category::Modifier,
            Behavior::Action => Category::Action,
        }
    }
}

macro_rules! rules {
    ($($variant:ident $name:literal $deck:ident $behavior:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum RuleId {
            $(#[serde(rename = $name)] $variant,)*
        }

        impl RuleId {
            pub const ALL: &'static [RuleId] = &[$(RuleId::$variant,)*];

            pub fn deck(self) -> Deck {
                match self {
                    $(RuleId::$variant => Deck::$deck,)*
                }
            }

            pub fn behavior(self) -> Behavior {
                match self {
                    $(RuleId::$variant => $behavior,)*
                }
            }
        }
    };
}

use Behavior as B;

rules! {
    Classic0 "CLASSIC_0" Classic B::Number(0);
    Classic1 "CLASSIC_1" Classic B::Number(1);
    Classic2 "CLASSIC_2" Classic B::Number(2);
    Classic3 "CLASSIC_3" Classic B::Number(3);
    Classic4 "CLASSIC_4" Classic B::Number(4);
    Classic5 "CLASSIC_5" Classic B::Number(5);
    Classic6 "CLASSIC_6" Classic B::Number(6);
    Classic7 "CLASSIC_7" Classic B::Number(7);
    Classic8 "CLASSIC_8" Classic B::Number(8);
    Classic9 "CLASSIC_9" Classic B::Number(9);
    Classic10 "CLASSIC_10" Classic B::Number(10);
    Classic11 "CLASSIC_11" Classic B::Number(11);
    Classic12 "CLASSIC_12" Classic B::Number(12);
    ClassicPlus2 "CLASSIC_PLUS_2" Classic B::Add(2);
    ClassicPlus4 "CLASSIC_PLUS_4" Classic B::Add(4);
    ClassicPlus6 "CLASSIC_PLUS_6" Classic B::Add(6);
    ClassicPlus8 "CLASSIC_PLUS_8" Classic B::Add(8);
    ClassicPlus10 "CLASSIC_PLUS_10" Classic B::Add(10);
    ClassicX2 "CLASSIC_X2" Classic B::Multiply2;
    ClassicFreeze "CLASSIC_FREEZE" Classic B::Action;
    ClassicFlipThree "CLASSIC_FLIP_THREE" Classic B::Action;
    ClassicSecondChance "CLASSIC_SECOND_CHANCE" Classic B::Action;
    VengeanceZero "VENGEANCE_ZERO" Vengeance B::Number(0);
    Vengeance1 "VENGEANCE_1" Vengeance B::Number(1);
    Vengeance2 "VENGEANCE_2" Vengeance B::Number(2);
    Vengeance3 "VENGEANCE_3" Vengeance B::Number(3);
    Vengeance4 "VENGEANCE_4" Vengeance B::Number(4);
    Vengeance5 "VENGEANCE_5" Vengeance B::Number(5);
    Vengeance6 "VENGEANCE_6" Vengeance B::Number(6);
    Vengeance7 "VENGEANCE_7" Vengeance B::Number(7);
    Vengeance8 "VENGEANCE_8" Vengeance B::Number(8);
    Vengeance9 "VENGEANCE_9" Vengeance B::Number(9);
    Vengeance10 "VENGEANCE_10" Vengeance B::Number(10);
    Vengeance11 "VENGEANCE_11" Vengeance B::Number(11);
    Vengeance12 "VENGEANCE_12" Vengeance B::Number(12);
    Vengeance13 "VENGEANCE_13" Vengeance B::Number(13);
    VengeanceUnlucky7 "VENGEANCE_UNLUCKY_7" Vengeance B::Number(7);
    VengeanceLucky13 "VENGEANCE_LUCKY_13" Vengeance B::Number(13);
    VengeanceMinus2 "VENGEANCE_MINUS_2" Vengeance B::Add(-2);
    VengeanceMinus4 "VENGEANCE_MINUS_4" Vengeance B::Add(-4);
    VengeanceMinus6 "VENGEANCE_MINUS_6" Vengeance B::Add(-6);
    VengeanceMinus8 "VENGEANCE_MINUS_8" Vengeance B::Add(-8);
    VengeanceMinus10 "VENGEANCE_MINUS_10" Vengeance B::Add(-10);
    VengeanceDiv2 "VENGEANCE_DIV2" Vengeance B::Divide2;
    VengeanceJustOneMore "VENGEANCE_JUST_ONE_MORE" Vengeance B::Action;
    VengeanceFlipFour "VENGEANCE_FLIP_FOUR" Vengeance B::Action;
    VengeanceSteal "VENGEANCE_STEAL" Vengeance B::Action;
    VengeanceSwap "VENGEANCE_SWAP" Vengeance B::Action;
    VengeanceDiscard "VENGEANCE_DISCARD" Vengeance B::Action;
}

impl RuleId {
    pub fn category(self) -> Category {
        self.behavior().category()
    }

    pub fn number_value(self) -> Option<i32> {
        match self.behavior() {
            Behavior::Number(value) => Some(value),
            _ => None,
        }
    }

    pub fn is_card_targeting(self) -> bool {
        matches!(
            self,
            RuleId::VengeanceSteal | RuleId::VengeanceSwap | RuleId::VengeanceDiscard
        )
    }

    pub fn classic_number(value: i32) -> RuleId {
        const NUMBERS: [RuleId; 13] = [
            RuleId::Classic0,
            RuleId::Classic1,
            RuleId::Classic2,
            RuleId::Classic3,
            RuleId::Classic4,
            RuleId::Classic5,
            RuleId::Classic6,
            RuleId::Classic7,
            RuleId::Classic8,
            RuleId::Classic9,
            RuleId::Classic10,
            RuleId::Classic11,
            RuleId::Classic12,
        ];

        NUMBERS[value as usize]
    }

    pub fn vengeance_number(value: i32) -> RuleId {
        const NUMBERS: [RuleId; 14] = [
            RuleId::VengeanceZero,
            RuleId::Vengeance1,
            RuleId::Vengeance2,
            RuleId::Vengeance3,
            RuleId::Vengeance4,
            RuleId::Vengeance5,
            RuleId::Vengeance6,
            RuleId::Vengeance7,
            RuleId::Vengeance8,
            RuleId::Vengeance9,
            RuleId::Vengeance10,
            RuleId::Vengeance11,
            RuleId::Vengeance12,
            RuleId::Vengeance13,
        ];

        NUMBERS[value as usize]
    }
}

pub fn classic_deck() -> Vec<RuleId> {
    let mut deck = Vec::new();

    for value in 0..=12 {
        let copies = if value == 0 { 1 } else { value };
        deck.extend(std::iter::repeat_n(RuleId::classic_number(value), copies as usize));
    }

    deck.extend([
        RuleId::ClassicPlus2,
        RuleId::ClassicPlus4,
        RuleId::ClassicPlus6,
        RuleId::ClassicPlus8,
        RuleId::ClassicPlus10,
        RuleId::ClassicX2,
    ]);

    for action in [
        RuleId::ClassicFreeze,
        RuleId::ClassicFlipThree,
        RuleId::ClassicSecondChance,
    ] {
        deck.extend(std::iter::repeat_n(action, 3));
    }

    deck
}

pub fn vengeance_deck() -> Vec<RuleId> {
    let mut deck = Vec::new();

    for value in 0..=13 {
        let copies = match value {
            0 => 1,
            7 | 13 => value - 1,
            _ => value,
        };
        deck.extend(std::iter::repeat_n(RuleId::vengeance_number(value), copies as usize));
    }

    deck.extend([
        RuleId::VengeanceUnlucky7,
        RuleId::VengeanceLucky13,
        RuleId::VengeanceMinus2,
        RuleId::VengeanceMinus4,
        RuleId::VengeanceMinus6,
        RuleId::VengeanceMinus8,
        RuleId::VengeanceMinus10,
        RuleId::VengeanceDiv2,
    ]);

    for action in [
        RuleId::VengeanceJustOneMore,
        RuleId::VengeanceFlipFour,
        RuleId::VengeanceSteal,
        RuleId::VengeanceSwap,
        RuleId::VengeanceDiscard,
    ] {
        deck.extend(std::iter::repeat_n(action, 2));
    }

    deck
}
