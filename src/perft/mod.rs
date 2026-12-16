use crate::play::{
    r#move::{make_move, unmake_move},
    GameState,
};

/// Known perft counts from https://www.chessprogramming.org/Perft_Results
const PERFT_STARTPOS: &[(u64, u64)] = &[
    (1, 20),
    (2, 400),
    (3, 8902),
    (4, 197281),
    (5, 4_865_609),
];

pub fn run_perft(state: &mut GameState, depth: u64) -> u64 {
    state
        .position
        .legal_moves()
        .map(|mv| {
            let mut s = state.clone();
            match make_move(mv, &mut s) {
                Ok(()) => {}
                Err(e) => {
                    println!("error making move: {:?}", mv.to_string());
                    e.print_msg()
                }
            };
            let nodes: u64 = perft(&mut s, depth - 1);
            println!("depth {depth}: {mv}: {nodes}");
            nodes
        })
        .fold(0, |acc, x| acc + x)
}

fn perft(state: &mut GameState, depth: u64) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut nodes: u64 = 0;
    for mv in state.position.legal_moves() {
        match make_move(mv, state) {
            Ok(()) => {}
            Err(e) => {
                println!("\n\rerror making move: {:?}", mv.to_string());
                println!("board: {:?}", state.position.board);
                e.print_msg()
            }
        };
        nodes += perft(state, depth - 1);
        match unmake_move(mv, state) {
            Ok(()) => {}
            Err(e) => {
                println!("\n\rerror unmaking move: {:?}", mv.to_string());
                println!("board: {:?}", state.position.board);
                e.print_msg()
            }
        };
    }
    nodes
}

/// Run perft from the given state and return the node count (no logging).
/// Useful for tests and divide-style debugging.
pub fn perft_count(state: &mut GameState, depth: u64) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut nodes: u64 = 0;
    for mv in state.position.legal_moves() {
        if make_move(mv, state).is_ok() {
            nodes += perft_count(state, depth - 1);
            let _ = unmake_move(mv, state);
        }
    }
    nodes
}

/// Run perft divide: return (move_uci, count) for each first move. Order matches legal_moves().
pub fn perft_divide(state: &mut GameState, depth: u64) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    if depth == 0 {
        return out;
    }
    for mv in state.position.legal_moves() {
        if make_move(mv, state).is_ok() {
            let nodes = perft_count(state, depth - 1);
            out.push((mv.to_string(), nodes));
            let _ = unmake_move(mv, state);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// Perft from start position must match known counts (catches en passant and other bugs).
    #[test]
    fn perft_startpos_known_depths() {
        for &(depth, expected) in PERFT_STARTPOS {
            let mut state = GameState::default();
            let got = run_perft(&mut state, depth);
            assert_eq!(
                got, expected,
                "perft({}) from startpos: got {}, expected {}",
                depth, got, expected
            );
        }
    }

    /// Position after 1.e3 e5 2.d4 (black to move). Used to isolate the perft(4) undercount:
    /// this position is reached from 4 first moves (e3, c3, d3, Nf3) and is where we lose 8 nodes each.
    /// Expected values: verify with `go perft 2` / `go perft 3` from this FEN in Stockfish.
    #[test]
    fn perft_after_e3_e5_d4() {
        // Position after 1.e3 e5 2.d4 - black to move, no en passant
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/3P4/4P3/PPP2PPP/RNBQKBNR b KQkq - 0 2";
        let mut state = GameState::from_fen(fen).unwrap();

        let got_2 = perft_count(&mut state, 2);
        // Perft(2): Stockfish gives 1050
        const EXPECTED_PERFT_2: u64 = 1050;
        assert_eq!(
            got_2, EXPECTED_PERFT_2,
            "perft(2) from 1.e3 e5 2.d4: got {}, expected {} (Stockfish)",
            got_2, EXPECTED_PERFT_2
        );

        let got_3 = perft_count(&mut state, 3);
        // Perft(3): Stockfish gives 32849
        const EXPECTED_PERFT_3: u64 = 32_849;
        assert_eq!(
            got_3, EXPECTED_PERFT_3,
            "perft(3) from 1.e3 e5 2.d4: got {}, expected {} (Stockfish)",
            got_3, EXPECTED_PERFT_3
        );
    }

    /// Stockfish perft(2) divide from 1.e3 e5 2.d4 (black to move). Used to find which move we miscount.
    const STOCKFISH_PERFT_2_DIVIDE: &[(&str, u64)] = &[
        ("e5e4", 33),
        ("a7a6", 35),
        ("b7b6", 35),
        ("c7c6", 35),
        ("d7d6", 35),
        ("f7f6", 35),
        ("g7g6", 35),
        ("h7h6", 35),
        ("a7a5", 35),
        ("b7b5", 34),
        ("c7c5", 36),
        ("d7d5", 34),
        ("f7f5", 35),
        ("g7g5", 35),
        ("h7h5", 35),
        ("e5d4", 35),
        ("b8a6", 35),
        ("b8c6", 35),
        ("g8f6", 35),
        ("g8h6", 35),
        ("g8e7", 35),
        ("f8a3", 34),
        ("f8b4", 6),
        ("f8c5", 36),
        ("f8d6", 35),
        ("f8e7", 35),
        ("d8h4", 32),
        ("d8g5", 35),
        ("d8f6", 35),
        ("d8e7", 35),
        ("e8e7", 35),
    ];

    /// Perft(3) after 1.d4 d5 (black just played). Stockfish: 20675.
    #[test]
    fn perft_after_d4_d5() {
        let fen = "rnbqkbnr/ppp1pppp/8/3p4/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - 0 2";
        let mut state = GameState::from_fen(fen).unwrap();
        let got = perft_count(&mut state, 3);
        const EXPECTED: u64 = 20_675;
        assert_eq!(got, EXPECTED, "perft(3) after 1.d4 d5: got {}, expected {} (Stockfish)", got, EXPECTED);
    }

    /// Stockfish perft(2) divide after 1.d4 e5 (white to move). Total 891.
    const STOCKFISH_PERFT_2_AFTER_D4_E5: &[(&str, u64)] = &[
        ("a2a3", 31), ("b2b3", 31), ("c2c3", 31), ("e2e3", 31), ("f2f3", 31), ("g2g3", 31), ("h2h3", 31),
        ("d4d5", 29), ("a2a4", 31), ("b2b4", 30), ("c2c4", 31), ("e2e4", 30), ("f2f4", 32), ("g2g4", 31), ("h2h4", 31), ("d4e5", 29),
        ("b1d2", 31), ("b1a3", 31), ("b1c3", 31), ("g1f3", 31), ("g1h3", 31),
        ("c1d2", 31), ("c1e3", 31), ("c1f4", 32), ("c1g5", 28), ("c1h6", 30),
        ("d1d2", 31), ("d1d3", 31), ("e1d2", 31),
    ];

    #[test]
    fn perft_divide_d4_e5_vs_stockfish() {
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - 0 2";
        let mut state = GameState::from_fen(fen).unwrap();
        let our_divide = perft_divide(&mut state, 2);
        let our_map: HashMap<String, u64> = our_divide.into_iter().collect();
        for &(mv, expected) in STOCKFISH_PERFT_2_AFTER_D4_E5 {
            let got = our_map.get(mv).copied().unwrap_or(0);
            assert_eq!(got, expected, "move {}: got {}, expected {} (Stockfish)", mv, got, expected);
        }
        assert_eq!(our_map.values().sum::<u64>(), 891, "perft(2) total");
    }

    /// Stockfish perft(3) divide after 1.d4 e5. Total 26048. We get 26043 (5 short).
    const STOCKFISH_PERFT_3_AFTER_D4_E5: &[(&str, u64)] = &[
        ("a2a3", 840), ("b2b3", 895), ("c2c3", 921), ("e2e3", 1050), ("f2f3", 815), ("g2g3", 899), ("h2h3", 836),
        ("d4d5", 810), ("a2a4", 898), ("b2b4", 869), ("c2c4", 925), ("e2e4", 1103), ("f2f4", 812), ("g2g4", 896), ("h2h4", 898), ("d4e5", 897),
        ("b1d2", 731), ("b1a3", 833), ("b1c3", 915), ("g1f3", 930), ("g1h3", 867),
        ("c1d2", 883), ("c1e3", 839), ("c1f4", 955), ("c1g5", 901), ("c1h6", 879),
        ("d1d2", 914), ("d1d3", 1311), ("e1d2", 726),
    ];

    #[test]
    fn perft_divide_3_d4_e5_vs_stockfish() {
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - 0 2";
        let mut state = GameState::from_fen(fen).unwrap();
        let our_divide = perft_divide(&mut state, 3);
        let our_map: HashMap<String, u64> = our_divide.into_iter().collect();
        for &(mv, expected) in STOCKFISH_PERFT_3_AFTER_D4_E5 {
            let got = our_map.get(mv).copied().unwrap_or(0);
            assert_eq!(got, expected, "move {}: got {}, expected {} (Stockfish)", mv, got, expected);
        }
        assert_eq!(our_map.values().sum::<u64>(), 26048, "perft(3) total");
    }

    /// Perft(2) after 1.d4 e5 2.c3 (black to move). Stockfish: 921. We get 920 (1 short).
    const STOCKFISH_PERFT_2_AFTER_D4_E5_C3: &[(&str, u64)] = &[
        ("e5e4", 28), ("a7a6", 30), ("b7b6", 30), ("c7c6", 30), ("d7d6", 30), ("f7f6", 30), ("g7g6", 30), ("h7h6", 30),
        ("a7a5", 30), ("b7b5", 30), ("c7c5", 31), ("d7d5", 29), ("f7f5", 30), ("g7g5", 29), ("h7h5", 30), ("e5d4", 30),
        ("b8a6", 30), ("b8c6", 30), ("g8f6", 30), ("g8h6", 30), ("g8e7", 30),
        ("f8a3", 29), ("f8b4", 29), ("f8c5", 31), ("f8d6", 30), ("f8e7", 30),
        ("d8h4", 27), ("d8g5", 28), ("d8f6", 30), ("d8e7", 30), ("e8e7", 30),
    ];

    #[test]
    fn perft_divide_2_d4_e5_c3_vs_stockfish() {
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/3P4/2P5/PP2PPPP/RNBQKBNR b KQkq - 0 2";
        let mut state = GameState::from_fen(fen).unwrap();
        let our_divide = perft_divide(&mut state, 2);
        let our_map: HashMap<String, u64> = our_divide.into_iter().collect();
        for &(mv, expected) in STOCKFISH_PERFT_2_AFTER_D4_E5_C3 {
            let got = our_map.get(mv).copied().unwrap_or(0);
            assert_eq!(got, expected, "move {}: got {}, expected {} (Stockfish)", mv, got, expected);
        }
        assert_eq!(our_map.values().sum::<u64>(), 921, "perft(2) total");
    }

    /// After 1.d4 e5 2.c3 Bb4 white has 29 legal moves including c3b4 (capture the pinning bishop).
    #[test]
    fn legal_moves_after_d4_e5_c3_bb4_includes_c3b4() {
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/1b1P4/2P5/PP2PPPP/RNBQKBNR w KQkq - 1 3";
        let state = GameState::from_fen(fen).unwrap();
        let move_strs: Vec<String> = state.position.legal_moves().map(|m| m.to_string()).collect();
        assert_eq!(move_strs.len(), 29, "white should have 29 legal moves");
        assert!(move_strs.contains(&"c3b4".to_string()), "must include c3b4 (capture pinning bishop)");
    }

    #[test]
    fn perft_divide_e3_e5_d4_vs_stockfish() {
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/3P4/4P3/PPP2PPP/RNBQKBNR b KQkq - 0 2";
        let mut state = GameState::from_fen(fen).unwrap();
        let our_divide = perft_divide(&mut state, 2);
        let our_map: HashMap<String, u64> = our_divide.into_iter().collect();
        let mut total = 0u64;
        for &(mv, expected) in STOCKFISH_PERFT_2_DIVIDE {
            let got = our_map.get(mv).copied().unwrap_or(0);
            total += got;
            assert_eq!(
                got, expected,
                "move {}: got {}, expected {} (Stockfish)",
                mv, got, expected
            );
        }
        assert_eq!(total, 1050, "perft(2) total should be 1050");
    }
}
