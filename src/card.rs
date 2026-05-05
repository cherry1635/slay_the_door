use std::collections::HashMap;
use std::fs;

struct CardTurnChoice {
    loop_index: u32,
    choice: String,
}

struct Node {
    loop_index: usize,
    choice: String,
    damage: i32,
    defend: i32,
    children: Vec<usize>,
}

pub struct CardFlowPlayer {
    turn: u32,
    hand: [String; 10],
    discard: Vec<String>,
    draw: Vec<String>, // deck - first_hand
}

impl CardFlowPlayer {
    pub fn new(turn: u32) -> Self {
        Self {
            turn,
            hand: std::array::from_fn(|_| String::new()),
            discard: Vec::new(),
            draw: Vec::new(),
        }
    }

    pub fn hand(
        &mut self,
    ) -> (
        HashMap<String, usize>,
        HashMap<String, usize>,
        HashMap<String, usize>,
        HashMap<String, i64>,
    ) {
        // read resrc.toml & print hand
        let text = fs::read_to_string("src/resrc.toml").expect("failed to read src/resrc.toml");
        print_turn(&text, self.turn);
        let (deck, card_values, card_costs, current_hand, monster_values) =
            parse_resrc(&text, self.turn);

        self.hand = std::array::from_fn(|_| String::new());
        let hand_cards = expand_cards(&current_hand);
        for (index, card) in hand_cards.iter().take(self.hand.len()).enumerate() {
            self.hand[index] = card.clone();
        }

        self.draw = build_draw_pile(&deck, &current_hand);

        println!("turn: {}", self.turn);
        let visible_hand: Vec<&String> = self.hand.iter().filter(|card| !card.is_empty()).collect();

        println!("hand: {:?}", visible_hand);
        println!("hand_count: {:?}", current_hand);
        println!("card_values: {:?}", card_values);
        println!("card_costs: {:?}", card_costs);
        println!("monster_values: {:?}", monster_values);
        println!("draw: {:?}", self.draw);
        println!("discard: {:?}", self.discard);

        (current_hand, card_values, card_costs, monster_values)
    }
}

fn print_turn(text: &str, turn: u32) {
    let value: toml::Value = toml::from_str(text).expect("failed to parse src/resrc.toml as TOML");
    let turn_key = turn.to_string();

    let Some(turn_data) = value.get("turn").and_then(|turn| turn.get(&turn_key)) else {
        println!("turn.{} not found", turn);
        return;
    };

    println!("turn.{}: {}", turn, turn_data);
}

fn parse_resrc(
    text: &str,
    turn: u32,
) -> (
    HashMap<String, usize>,
    HashMap<String, usize>,
    HashMap<String, usize>,
    HashMap<String, usize>,
    HashMap<String, i64>,
) {
    let value: toml::Value = toml::from_str(text).expect("failed to parse src/resrc.toml as TOML");
    let turn_key = turn.to_string();

    let cards = value
        .get("Deck")
        .and_then(|deck| deck.get("card"))
        .and_then(|cards| cards.as_array())
        .expect("Deck.card must be an array");

    let deck = cards
        .iter()
        .map(|card| {
            let name = card
                .get("name")
                .and_then(|name| name.as_str())
                .expect("Deck.card.name must be a string")
                .to_string();
            let count = card
                .get("num")
                .and_then(|num| num.as_integer())
                .expect("Deck.card.num must be an integer") as usize;

            (name, count)
        })
        .collect();

    let card_values = cards
        .iter()
        .filter_map(|card| {
            let name = card.get("name").and_then(|name| name.as_str())?;
            let value = card.get("value").and_then(|value| value.as_integer())?;

            Some((name.to_string(), value as usize))
        })
        .collect();

    let first_hand = value
        .get("turn")
        .and_then(|turn| turn.get(&turn_key))
        .and_then(|turn_data| turn_data.as_table())
        .unwrap_or_else(|| panic!("turn.{} must be a table", turn))
        .iter()
        .filter_map(|(card_name, count)| {
            count
                .as_integer()
                .map(|count| (card_name.to_string(), count as usize))
        })
        .collect();

    let card_costs = cards
        .iter()
        .map(|card| {
            let name = card
                .get("name")
                .and_then(|name| name.as_str())
                .expect("Deck.card.name must be a string")
                .to_string();
            let cost = card
                .get("cost")
                .and_then(|cost| cost.as_integer())
                .unwrap_or(1) as usize;

            (name, cost)
        })
        .collect();

    let monster_values = value
        .get("turn")
        .and_then(|turn| turn.get(&turn_key))
        .and_then(|turn_data| turn_data.get("monster"))
        .and_then(|monster| monster.as_table())
        .map(|monster| {
            monster
                .iter()
                .map(|(name, value)| {
                    (
                        name.to_string(),
                        value.as_integer().unwrap_or_else(|| {
                            panic!("turn.{}.monster value must be an integer", turn)
                        }),
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    (deck, card_values, card_costs, first_hand, monster_values)
}

fn expand_cards(card_counts: &HashMap<String, usize>) -> Vec<String> {
    let mut cards = Vec::new();

    let mut card_names: Vec<&String> = card_counts.keys().collect();
    card_names.sort();

    for card_name in card_names {
        let count = card_counts[card_name];
        cards.extend(std::iter::repeat(card_name.clone()).take(count));
    }

    cards
}

fn build_draw_pile(
    deck: &HashMap<String, usize>,
    first_hand: &HashMap<String, usize>,
) -> Vec<String> {
    let mut draw = HashMap::new();

    for (card_name, deck_count) in deck {
        let hand_count = first_hand.get(card_name).copied().unwrap_or(0);
        draw.insert(card_name.clone(), deck_count.saturating_sub(hand_count));
    }

    expand_cards(&draw)
}
