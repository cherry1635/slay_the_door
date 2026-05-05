mod card;
mod dst_algo {
    #[allow(non_snake_case)]
    pub mod DAG;
}
mod math_sup;

fn test_choice(start_turn: u32) {
    

    let mut previous_turn_boost = false;

    for turn in start_turn..start_turn + 2 {
        println!("\n===== turn {} =====", turn);

        let mut card_player = card::CardFlowPlayer::new(turn);
        let (hand_count, card_values, card_costs, monster_values) = card_player.hand();
        math_sup::print_card_combinations(&hand_count, &card_costs, 3);
        math_sup::show_combi(
            &hand_count,
            &card_values,
            &card_costs,
            &monster_values,
            previous_turn_boost,
        );

        previous_turn_boost = hand_count.get("B").copied().unwrap_or(0) > 0;
    }
}

fn road_map_gen() {
    println!("Card Playing!");
    let road_map = dst_algo::DAG::RoadMap::generate_from_constraint_file(
        16,
        "src/dst_algo/map_constraint.toml",
    );
    road_map
        .write_svg("road_map.svg")
        .expect("failed to write road_map.svg");
    println!("road map image: road_map.svg");
}

use clap::{Parser, Subcommand};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Turn {
        id: u32,
    },
    Road,
}


fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Turn { id } => {
            test_choice(id);
        }
        Commands::Road => {
            road_map_gen();
        }
    }
}
