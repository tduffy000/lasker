use super::Position;
use crate::play::{
    board::bitboard::Bitboard,
    constants::DIRECTIONS,
    r#move::Move,
    types::{Piece, PieceType, Square},
};

/// King safety for the side to move, valid only for this move list.
pub(super) struct KingAttackInfo {
    king: Square,
    pinned: Bitboard,
    checkers: Bitboard,
    // Squares between the king and each checker, including the checker itself.
    attack_lines: Bitboard,
}

impl KingAttackInfo {
    pub(super) fn new(pos: &Position) -> Self {
        let us = pos.side_to_move;
        let king = pos.board.king_sq(us);
        let mut info = Self {
            king,
            pinned: Bitboard::empty(),
            checkers: Bitboard::empty(),
            attack_lines: Bitboard::empty(),
        };

        // Search outwards from the king. A slider with a clear path checks us.
        // With exactly one friendly piece in the way it pins that piece instead.
        for i in Piece::of(PieceType::King, us).attack_direction_idx() {
            let dir = DIRECTIONS[i] as i8;
            let mut ray = Bitboard::empty();
            let mut blocker: Option<Square> = None;
            for distance in 1..=7 {
                let target = king + dir * distance;
                if target < 0 {
                    break;
                }
                let sq = Square::from_mailbox_no(target);
                ray |= sq.into();
                let Some(piece) = pos.board.piece(&sq) else {
                    continue;
                };
                if piece.color() == us && blocker.is_none() {
                    blocker = Some(sq);
                    continue;
                }

                // attack_direction_idx looks back from the target to the attacker,
                // so it also selects the right diagonals for enemy pawns.
                if piece.color() != us
                    && piece.attack_direction_idx().contains(&i)
                    && (piece.can_slide() || distance == 1)
                {
                    if let Some(pinned) = blocker {
                        info.pinned |= pinned.into();
                    } else {
                        info.checkers |= sq.into();
                        info.attack_lines |= ray;
                    }
                }
                break;
            }
        }

        let knight = Piece::of(PieceType::Knight, us.opposing());
        for &dir in &DIRECTIONS[knight.attack_direction_idx()] {
            let target = king + dir as i8;
            if target >= 0 {
                let sq = Square::from_mailbox_no(target);
                if pos.board.piece(&sq) == Some(knight) {
                    info.checkers |= sq.into();
                    info.attack_lines |= sq.into();
                }
            }
        }
        info
    }

    pub(super) fn is_legal(&self, pos: &Position, mv: Move) -> bool {
        // Castling generation already checked the transit and destination squares.
        if mv.castle() {
            return self.checkers == Bitboard::empty();
        }

        // These moves can expose a new line of attack. En passant can also
        // capture a checker on a different square from the destination.
        if mv.from_sq() == self.king || mv.en_passant() || self.is_pinned(mv.from_sq()) {
            let mut board = pos.board;
            if mv.captured().is_some() {
                board.remove_piece(mv.capture_sq()).unwrap();
            }
            board.move_piece(mv.from_sq(), mv.to_sq()).unwrap();
            return !board.is_king_in_check(pos.side_to_move);
        }

        match self.checkers.pop_count() {
            0 => true,
            1 => (self.attack_lines & mv.to_sq().into()).0 != 0,
            _ => false,
        }
    }

    fn is_pinned(&self, sq: Square) -> bool {
        (self.pinned & sq.into()).0 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::types::Square::*;

    fn info(fen: &str) -> KingAttackInfo {
        KingAttackInfo::new(&Position::from_fen(fen).unwrap())
    }

    #[test]
    fn pins_are_independent_of_check() {
        // The knight checks e1. Only the rook on e2 shields the king from e8.
        let attacks = info("4r2k/8/8/8/8/5n2/3PR3/4K3 w - -");
        assert_eq!(attacks.checkers, F3.into());
        assert_eq!(attacks.attack_lines, F3.into());
        assert_eq!(attacks.pinned, E2.into());

        let two_blockers = info("4r2k/8/8/8/8/4P3/4R3/4K3 w - -");
        assert_eq!(two_blockers.pinned, Bitboard::empty());
        assert_eq!(two_blockers.checkers, Bitboard::empty());
    }

    #[test]
    fn attack_lines_include_the_checker_and_blocking_squares() {
        let attacks = info("7k/8/8/8/1b6/8/8/4K3 w - -");
        assert_eq!(attacks.checkers, B4.into());
        assert_eq!(attacks.attack_lines, Bitboard::from(vec![D2, C3, B4]));
        assert_eq!(attacks.pinned, Bitboard::empty());
    }

    #[test]
    fn only_adjacent_enemy_pawns_in_the_right_direction_check() {
        let white = info("7k/8/2p5/5p2/4K3/3p4/8/8 w - -");
        assert_eq!(white.checkers, F5.into());
        let black = info("8/8/3P4/4k3/5P2/2P5/8/7K b - -");
        assert_eq!(black.checkers, F4.into());
    }

    #[test]
    fn pins_for_both_sides() {
        let fen = "rnb1k1nr/pp3ppp/4p3/3NP2Q/1bPP3q/8/PP1B1PPP/R3KBNR";
        assert_eq!(
            info(&format!("{fen} w - -")).pinned,
            Bitboard::from(vec![D2, F2])
        );
        assert_eq!(info(&format!("{fen} b - -")).pinned, F7.into());
    }
}
