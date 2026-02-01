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

#[cfg(test)]
mod tests {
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
}
