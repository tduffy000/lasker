use std::io::{self, stdin, IsTerminal};

use lasker::{run_perft, GameState};

fn handle_position(mut buf: String) -> GameState {
    let mut whitespace_it = buf.split_ascii_whitespace();
    whitespace_it.next(); // consume position
    if let Some(sub) = whitespace_it.next() {
        if sub == "fen" {
            let fen_str = whitespace_it
                .fold(String::new(), |mut acc, el| {
                    acc.push_str(" ");
                    acc.push_str(el);
                    acc
                })
                .trim()
                .to_string();
            GameState::from_fen(fen_str).unwrap()
        } else {
            GameState::default()
        }
    } else {
        GameState::default()
    }
}

fn handle_perft(buf: String, pos: &mut GameState) {
    if let Some(depth_str) = buf.split_ascii_whitespace().next_back() {
        pos.print_board();
        let depth = depth_str.parse().unwrap();
        let nodes_searched = run_perft(pos, depth);
        println!("\ntotal nodes searched: {nodes_searched}");
    }
}

fn handle_show(text: &str, pos: &GameState) {
    let board = &pos.position.board;
    let mv = pos.position.legal_moves().find(|mv| {
        mv.to_string() == text || (mv.castle() && format!("{}{}", mv.from_sq(), mv.to_sq()) == text)
    });
    if let Some(mv) = mv {
        let color = io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
        print!("{}", mv.on_board(board, color));
    } else {
        println!("No matching move in this position: {text}");
    }
}

pub fn uci_loop() -> Result<(), io::Error> {
    let stdin = stdin();
    let mut pos = GameState::default();

    loop {
        let mut buf = String::new();
        if stdin.read_line(&mut buf)? == 0 {
            break;
        }
        let mut words = buf.split_whitespace();

        if buf.trim() == "quit" {
            break;
        } else if buf.starts_with("position") {
            pos = handle_position(buf);
        } else if buf.starts_with("go perft") {
            handle_perft(buf, &mut pos);
        } else if words.next() == Some("show") {
            match (words.next(), words.next()) {
                (Some(text), None) => handle_show(text, &pos),
                _ => println!("usage: show g1f3"),
            }
        }
    }
    Ok(())
}
