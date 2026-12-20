mod king_attack_info;

use super::{
    board::Board,
    error::FENParsingError,
    move_gen,
    r#move::MoveList,
    types::{CastlingRights, Color, PieceType, Square},
};
use king_attack_info::KingAttackInfo;

#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord)]
pub struct Position {
    pub board: Board,
    pub side_to_move: Color,
    pub en_passant: Option<Square>,
    pub castling_permissions: CastlingRights, // bits = [ wK, wQ, bK, bQ ]
}

impl Default for Position {
    fn default() -> Self {
        Self {
            board: Board::default(),
            side_to_move: Color::White,
            en_passant: None,
            castling_permissions: CastlingRights::all(),
        }
    }
}

impl Position {
    pub fn from_fields(fields: Vec<String>) -> Result<Position, FENParsingError> {
        let n_req_fields = 4;
        if fields.len() != n_req_fields {
            return Err(FENParsingError::new(format!(
                "Incorrect number of fields to parse position. Expected {}, got {}",
                n_req_fields,
                fields.len()
            )));
        }

        let mut pos = Position::default();

        // board
        pos.board = Board::from_fen(&fields[0])?;

        // piece to move
        if fields[1] == "b".to_string() {
            pos.side_to_move = Color::Black
        }

        // castling
        pos.castling_permissions = CastlingRights::from_fen(&fields[2])?;

        // en passant
        pos.en_passant = Square::from_fen(&fields[3])?;

        Ok(pos)
    }

    ///
    ///
    pub fn from_fen(fen: impl ToString) -> Result<Position, FENParsingError> {
        let fields: Vec<String> = fen.to_string().split(' ').map(|s| s.to_string()).collect();
        Position::from_fields(fields)
    }

    pub fn flip_side(&mut self) {
        self.side_to_move = match self.side_to_move {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
    }

    pub fn legal_moves(&self) -> MoveList {
        let attacks = KingAttackInfo::new(self);
        let mut moves = self.pseudo_legal_moves();
        moves.retain(|mv| attacks.is_legal(self, mv));
        moves
    }

    fn pseudo_legal_moves(&self) -> MoveList {
        let color = self.side_to_move;
        let mut moves = MoveList::empty();

        for piece in self.board.pieces(color) {
            for sq in self.board.bitboard(piece) {
                if piece.piece_type() == PieceType::Pawn {
                    move_gen::generate_pawn_moves(self, sq, &mut moves);
                } else {
                    move_gen::generate_moves(self, piece, sq, &mut moves);
                }
            }
        }
        moves
    }

    // TODO: use piece Type here
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn test_from_fields() {
        let ok_fields: Vec<String> = vec!["8/5k2/3p4/1p1Pp2p/pP2Pp1P/P4P1K/8/8", "b", "-", "-"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(Position::from_fields(ok_fields).is_ok());
        let err_fields: Vec<String> = vec!["8/5k2/3p4/1p1Pp2p/pP2Pp1P/P4P1K/8/8", "b"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(Position::from_fields(err_fields).is_err());
    }

    #[test]
    fn test_from_fen() {
        let ok_fen = "8/5k2/3p4/1p1Pp2p/pP2Pp1P/P4P1K/8/8 b - -";
        assert!(Position::from_fen(ok_fen).is_ok());
        let err_fen = "8/5k2/3p4/1p1Pp2p/pP2Pp1P/P4P1K/8/8 b";
        assert!(Position::from_fen(err_fen).is_err());
    }

    #[test]
    fn pinned_pieces_can_stay_on_the_pin_line() {
        for (fen, from, expected) in [
            (
                "4r2k/8/8/8/8/8/4P3/4K3 w - -",
                Square::E2,
                &["e2e3", "e2e4"][..],
            ),
            (
                "4r2k/8/8/8/8/8/4R3/4K3 w - -",
                Square::E2,
                &["e2e3", "e2e4", "e2e5", "e2e6", "e2e7", "e2e8"][..],
            ),
            ("4r2k/8/8/8/8/8/4N3/4K3 w - -", Square::E2, &[][..]),
        ] {
            let pos = Position::from_fen(fen).unwrap();
            let mut moves: Vec<_> = pos
                .legal_moves()
                .filter(|m| m.from_sq() == from)
                .map(|m| m.to_string())
                .collect();
            moves.sort();
            assert_eq!(moves, expected, "{}", fen);
        }
    }

    #[test]
    fn double_check_only_allows_king_moves() {
        let pos = Position::from_fen("4r2k/8/8/8/1b6/8/8/R3K3 w - -").unwrap();
        let moves = pos.legal_moves();
        assert!(moves.count() > 0);
        assert!(moves.into_iter().all(|mv| mv.from_sq() == Square::E1));
    }

    #[test]
    fn test_legal_moves() {
        let mut moves: Vec<_> = Position::default()
            .legal_moves()
            .map(|mv| mv.to_string())
            .collect();
        moves.sort();
        assert_eq!(
            moves,
            [
                "a2a3", "a2a4", "b1a3", "b1c3", "b2b3", "b2b4", "c2c3", "c2c4", "d2d3", "d2d4",
                "e2e3", "e2e4", "f2f3", "f2f4", "g1f3", "g1h3", "g2g3", "g2g4", "h2h3", "h2h4",
            ]
        );
    }
}
