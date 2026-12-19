use std::fmt;

use super::Board;
use crate::play::{constants::SQUARES, r#move::Move, types::Piece};

struct BoardView<'a> {
    board: &'a Board,
    preview: Option<Move>,
    color: bool,
}

impl fmt::Debug for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(
            &BoardView {
                board: self,
                preview: None,
                color: false,
            },
            f,
        )
    }
}

impl Move {
    /// Preview this move on its parent board without making it.
    pub fn on_board(self, board: &Board, color: bool) -> impl fmt::Display + '_ {
        BoardView {
            board,
            preview: Some(self),
            color,
        }
    }
}

#[derive(Clone, Copy)]
enum Mark {
    Plain,
    Source,
    Arrow(char),
    Capture,
}

fn marks(mv: Move) -> [Mark; 64] {
    let mut marks = [Mark::Plain; 64];
    let from = mv.from_sq();
    let to = mv.to_sq();
    let dx = to.file() as i8 - from.file() as i8;
    let dy = to.rank() as i8 - from.rank() as i8;
    marks[from as usize] = Mark::Source;

    // Knights jump over intervening pieces. Draw only their landing square.
    let arrow = match (dx, dy) {
        (-1, 2) => '↰',
        (1, 2) => '↱',
        (-1, -2) => '↲',
        (1, -2) => '↳',
        (-2, 1) => '⬑',
        (2, 1) => '⬏',
        (-2, -1) => '⬐',
        (2, -1) => '⬎',
        _ => {
            let arrows = [['↙', '↓', '↘'], ['←', '·', '→'], ['↖', '↑', '↗']];
            let arrow = arrows[(dy.signum() + 1) as usize][(dx.signum() + 1) as usize];
            let step = dy.signum() * 8 + dx.signum();
            for i in 1..dx.abs().max(dy.abs()) {
                marks[(from as i8 + i * step) as usize] = Mark::Arrow(arrow);
            }
            arrow
        }
    };
    marks[to as usize] = Mark::Arrow(arrow);
    if mv.captured().is_some() {
        let captured = if mv.en_passant() {
            // Same rank as the source, same file as the destination.
            (from as i8 + dx) as usize
        } else {
            to as usize
        };
        marks[captured] = Mark::Capture;
    }
    marks
}

impl fmt::Display for BoardView<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let marks = self.preview.map(marks).unwrap_or([Mark::Plain; 64]);
        let (green, red, reset) = if self.color {
            ("\x1b[32m", "\x1b[31m", "\x1b[0m")
        } else {
            ("", "", "")
        };

        writeln!(f)?;
        for (rank, squares) in SQUARES.chunks_exact(8).enumerate().rev() {
            write!(f, "{} ", rank + 1)?;
            // The brackets occupy the spaces on either side of the piece.
            let mut gap = " ";
            for sq in squares {
                let symbol = self.board.piece(sq).map_or('·', Piece::symbol);
                match marks[*sq as usize] {
                    Mark::Source => {
                        write!(f, "{green}[{symbol}]{reset}")?;
                        gap = "";
                        continue;
                    }
                    Mark::Arrow(arrow) => write!(f, "{gap}{green}{arrow}{reset}")?,
                    Mark::Capture => write!(f, "{gap}{red}{symbol}{reset}")?,
                    Mark::Plain => write!(f, "{gap}{symbol}")?,
                }
                gap = " ";
            }
            writeln!(f)?;
        }
        writeln!(f, "\n   a b c d e f g h")?;
        if let Some(mv) = self.preview {
            write!(f, "\n   {} → {}", mv.from_sq(), mv.to_sq())?;
            if let Some(piece) = mv.captured() {
                write!(f, " {red}× {}{reset}", piece.symbol())?;
            }
            if mv.en_passant() {
                write!(f, " e.p.")?;
            }
            if let Some(piece) = mv.promoted() {
                write!(f, " = {green}{}{reset}", piece.symbol())?;
            }
            if mv.castle() {
                write!(f, " ({mv})")?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::types::Square::*;

    #[test]
    fn preview_knight_leaves_intervening_pawns_visible() {
        let board = Board::default();
        let mv = Move::new(G1, F3, None, None, false, false, false);
        let text = mv.on_board(&board, false).to_string();
        assert!(text.contains("3  · · · · · ↰ · ·\n2  ♙ ♙ ♙ ♙ ♙ ♙ ♙ ♙\n1  ♖ ♘ ♗ ♕ ♔ ♗[♘]♖"));
        assert!(text.ends_with("g1 → f3\n"));
        assert!(!text.contains('\x1b'));
        assert_eq!(mv.to_string(), "g1f3");
    }

    #[test]
    fn preview_capture_stops_at_the_target() {
        let board = Board::from_fen("4k3/8/8/1n6/8/8/8/4KB2").unwrap();
        let mv = Move::new(F1, B5, Some(Piece::BlackKnight), None, false, false, false);
        let text = mv.on_board(&board, true).to_string();
        assert_eq!(text.matches("\x1b[32m↖\x1b[0m").count(), 3);
        assert!(text.contains("5  · \x1b[31m♞\x1b[0m ·"));
        assert!(text.contains("\x1b[32m[♗]\x1b[0m"));
    }

    #[test]
    fn preview_en_passant_marks_the_pawn_and_landing_square_separately() {
        let board = Board::from_fen("7k/8/8/6pP/8/8/8/K7").unwrap();
        let mv = Move::new(H5, G6, Some(Piece::BlackPawn), None, true, false, false);
        let text = mv.on_board(&board, true).to_string();
        assert!(text.contains("6  · · · · · · \x1b[32m↖\x1b[0m ·"));
        assert!(text.contains("5  · · · · · · \x1b[31m♟\x1b[0m"));
        assert!(text.ends_with("e.p.\n"));
    }
}
