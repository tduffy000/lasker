use super::{
    constants::DIRECTIONS,
    position::Position,
    r#move::{Move, MoveList},
    types::{Color, Piece, PieceType, Rank, Square},
    utils,
};

/// A single push or ordinary capture has four choices on the last rank.
fn push_pawn_move(
    moves: &mut MoveList,
    color: Color,
    from: Square,
    to: Square,
    captured: Option<Piece>,
) {
    if from.rank() == color.pawn_promo_rank() {
        for kind in [
            PieceType::Queen,
            PieceType::Rook,
            PieceType::Bishop,
            PieceType::Knight,
        ] {
            let promoted = Some(Piece::of(kind, color));
            moves.push(Move::new(from, to, captured, promoted, false, false, false));
        }
    } else {
        moves.push(Move::new(from, to, captured, None, false, false, false));
    }
}

// These generators check movement and occupancy. Position::legal_moves checks
// each candidate against the same KingAttackInfo.
pub(super) fn generate_pawn_moves(position: &Position, sq: Square, moves: &mut MoveList) {
    let us = position.side_to_move;
    let board = &position.board;
    let step = us.pawn_push_dir() as i8;
    let forward = sq + step;
    if forward >= 0 && !board.sq_taken(Square::from_mailbox_no(forward)) {
        if sq.rank() == us.pawn_start_rank() {
            let to = Square::from_mailbox_no(sq + 2 * step);
            if !board.sq_taken(to) {
                moves.push(Move::new(sq, to, None, None, false, true, false));
            }
        }
        push_pawn_move(moves, us, sq, Square::from_mailbox_no(forward), None);
    }

    let ep_rank = match us {
        Color::White => Rank::Rank6,
        Color::Black => Rank::Rank3,
    };
    for &dir in us.pawn_diagonals() {
        let target = sq + dir as i8;
        if target < 0 {
            continue;
        }
        let to = Square::from_mailbox_no(target);
        if let Some(piece) = board.piece(&to) {
            if piece.color() != us {
                push_pawn_move(moves, us, sq, to, Some(piece));
            }
        } else if position.en_passant == Some(to) && to.rank() == ep_rank {
            let pawn = Piece::of(PieceType::Pawn, us.opposing());
            let mv = Move::new(sq, to, Some(pawn), None, true, false, false);
            if board.piece(&mv.capture_sq()) == Some(pawn) {
                moves.push(mv);
            }
        }
    }
}

pub(super) fn generate_moves(position: &Position, piece: Piece, sq: Square, moves: &mut MoveList) {
    let dirs = &DIRECTIONS[piece.attack_direction_idx()];
    let color = piece.color();
    if piece.can_slide() {
        utils::recur_move_search(&position.board, color, dirs, moves, sq, 1);
        return;
    }

    // Knights and kings can take one step in each of their directions.
    for &dir in dirs {
        let target = sq + dir as i8;
        if target >= 0 {
            let to = Square::from_mailbox_no(target);
            if !position.board.sq_taken_by_color(to, color) {
                moves.push(Move::new(
                    sq,
                    to,
                    position.board.piece(&to),
                    None,
                    false,
                    false,
                    false,
                ));
            }
        }
    }

    if piece.piece_type() == PieceType::King {
        let rights = position.castling_permissions;
        let (home, kingside, queenside, [a, b, c, d, f, g, h]) = match piece.color() {
            Color::White => (
                Square::E1,
                rights.white_kingside(),
                rights.white_queenside(),
                [
                    Square::A1,
                    Square::B1,
                    Square::C1,
                    Square::D1,
                    Square::F1,
                    Square::G1,
                    Square::H1,
                ],
            ),
            Color::Black => (
                Square::E8,
                rights.black_kingside(),
                rights.black_queenside(),
                [
                    Square::A8,
                    Square::B8,
                    Square::C8,
                    Square::D8,
                    Square::F8,
                    Square::G8,
                    Square::H8,
                ],
            ),
        };
        if sq != home {
            return;
        }
        let board = &position.board;
        let rook = Some(Piece::of(PieceType::Rook, piece.color()));
        let safe = |s| !board.sq_taken(s) && !board.is_square_attacked(s, piece.opposing_color());
        if kingside && board.piece(&h) == rook && safe(f) && safe(g) {
            moves.push(Move::new(home, g, None, None, false, false, true));
        }
        if queenside && board.piece(&a) == rook && !board.sq_taken(b) && safe(d) && safe(c) {
            moves.push(Move::new(home, c, None, None, false, false, true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legal_pawn_moves(pos: &Position, from: Square) -> MoveList {
        let mut moves = pos.legal_moves();
        moves.retain(|mv| mv.from_sq() == from);
        moves
    }

    #[test]
    fn test_generate_pawn_moves_pawn_start() {
        // white pawn start
        let white_pos = Position::default();

        let white_moves = legal_pawn_moves(&white_pos, Square::A2);
        let white_expected = vec![
            Move::new(Square::A2, Square::A3, None, None, false, false, false),
            Move::new(Square::A2, Square::A4, None, None, false, true, false),
        ];
        assert_eq!(
            white_moves
                .sorted()
                .filter(|mv| !mv.is_placeholder())
                .collect::<Vec<Move>>(),
            white_expected
        );

        // black pawn start
        let black_init_fen = "rnbqkbnr/ppp1pppp/8/3p4/3P4/2N5/PPP1PPPP/R1BQKBNR b KQkq -";
        let black_pos = Position::from_fen(black_init_fen).unwrap();

        let black_moves = legal_pawn_moves(&black_pos, Square::E7);
        let black_expected = vec![
            Move::new(Square::E7, Square::E6, None, None, false, false, false),
            Move::new(Square::E7, Square::E5, None, None, false, true, false),
        ];
        assert_eq!(
            black_moves
                .sorted()
                .filter(|mv| !mv.is_placeholder())
                .collect::<Vec<Move>>(),
            black_expected
        );
    }

    #[test]
    fn test_generate_pawn_moves_respect_block() {
        // pawn start attempt with blocker (black bishop on a3)
        let a2_blocked_fen = "rnbqk1nr/ppp2ppp/4p3/3p4/3PP3/b1N5/PPP2PPP/R1BQKBNR w KQkq -";
        let a2_blocked_pos = Position::from_fen(a2_blocked_fen).unwrap();

        let a2_moves = legal_pawn_moves(&a2_blocked_pos, Square::A2);
        assert_eq!(a2_moves.count(), 0);

        // forward move with blocker
        let d5_blocked_fen = "rnbqk1nr/ppp2ppp/4p3/3pP2Q/3P4/b1N2P2/PPP3PP/R1B1KBNR b KQkq -";
        let d5_blocked_pos = Position::from_fen(d5_blocked_fen).unwrap();

        let d5_moves = legal_pawn_moves(&d5_blocked_pos, Square::D5);
        assert_eq!(d5_moves.count(), 0);
    }

    #[test]
    fn test_generate_pawn_moves_respect_pin() {
        // pawn start attempt with pin
        let f7_pinned_fen = "rnbqk1nr/ppp2ppp/4p3/3p3Q/3PP3/b1N5/PPP2PPP/R1B1KBNR b KQkq -";
        let f7_pinned_pos = Position::from_fen(f7_pinned_fen).unwrap();

        let f7_moves = legal_pawn_moves(&f7_pinned_pos, Square::F7);
        assert_eq!(f7_moves.count(), 0);

        // forward move respect pin
        let c3_pinned_fen = "rnbqk1nr/ppp2ppp/4p3/b2NP2Q/3P4/2P2P2/PP4PP/R1B1KBNR w KQkq -";
        let c3_pinned_pos = Position::from_fen(c3_pinned_fen).unwrap();

        let c3_moves = legal_pawn_moves(&c3_pinned_pos, Square::C3);
        assert_eq!(c3_moves.count(), 0);
    }

    #[test]
    fn test_pawn_blocks_check_pawn_start() {
        let fen = "rnbqkbnr/ppp1pppp/8/3p4/Q1P5/8/PP1PPPPP/RNB1KBNR b KQkq -";
        let pos = Position::from_fen(fen).unwrap();

        let b7_moves = legal_pawn_moves(&pos, Square::B7);
        let c7_moves = legal_pawn_moves(&pos, Square::C7);

        assert_eq!(c7_moves.count(), 1);
        assert_eq!(b7_moves.count(), 1);

        // TODO: add diagonal test cases
    }

    #[test]
    fn test_pawn_blocks_check_promo() {
        let ok_fen = "8/8/8/8/8/8/5p2/1K1k3R b - -";
        let ok_pos = Position::from_fen(ok_fen).unwrap();

        let ok_moves = legal_pawn_moves(&ok_pos, Square::F2);

        assert_eq!(ok_moves.count(), 4, "all four promotions block the rook");

        let not_ok_fen = "8/8/8/8/8/2K5/5p2/R2k4 b - -";
        let not_ok_pos = Position::from_fen(not_ok_fen).unwrap();

        let not_ok_moves = legal_pawn_moves(&not_ok_pos, Square::F2);

        assert_eq!(not_ok_moves.count(), 0);
    }

    #[test]
    fn test_pawn_blocks_check_capture() {
        let non_checking_piece_capture_se_diag_fen = "8/8/8/8/8/2K5/5p2/R2k2N1 b - -";
        let non_checking_piece_capture_sw_diag_fen = "8/8/8/8/8/2K5/5p2/R2kN3 b - -";
        let se_pos = Position::from_fen(non_checking_piece_capture_se_diag_fen).unwrap();
        let sw_pos = Position::from_fen(non_checking_piece_capture_sw_diag_fen).unwrap();

        let se_moves = legal_pawn_moves(&se_pos, Square::F2);
        let sw_moves = legal_pawn_moves(&sw_pos, Square::F2);

        assert_eq!(se_moves.count(), 0);
        assert_eq!(sw_moves.count(), 0);
    }

    fn pawn_moves(fen: &str, from: Square) -> Vec<Move> {
        let pos = Position::from_fen(fen).unwrap();
        legal_pawn_moves(&pos, from).collect()
    }

    #[test]
    fn test_generate_pawn_moves_forward() {
        let moves = pawn_moves("7k/8/8/8/4P3/8/8/K7 w - -", Square::E4);
        assert_eq!(
            moves,
            [Move::new(
                Square::E4,
                Square::E5,
                None,
                None,
                false,
                false,
                false
            )]
        );
    }

    #[test]
    fn test_generate_pawn_moves_promotion() {
        let moves = pawn_moves("4k3/P7/8/8/8/8/8/4K3 w - -", Square::A7);
        let mut names: Vec<_> = moves.iter().map(Move::to_string).collect();
        names.sort();
        assert_eq!(names, ["a7a8b", "a7a8n", "a7a8q", "a7a8r"]);
    }

    #[test]
    fn test_generate_pawn_moves_capture() {
        // The pawn is blocked on d4 and can only capture the knight on e4.
        let moves = pawn_moves("7k/8/8/3p4/3PN3/8/8/K7 b - -", Square::D5);
        assert_eq!(
            moves,
            [Move::new(
                Square::D5,
                Square::E4,
                Some(Piece::WhiteKnight),
                None,
                false,
                false,
                false,
            )]
        );
    }

    #[test]
    fn test_generate_pawn_moves_capture_promotion() {
        let moves = pawn_moves("4k3/8/8/8/8/8/1p6/RB2K3 b - -", Square::B2);
        assert!(moves.iter().all(|m| m.captured() == Some(Piece::WhiteRook)));
        let mut names: Vec<_> = moves.iter().map(Move::to_string).collect();
        names.sort();
        assert_eq!(names, ["b2a1b", "b2a1n", "b2a1q", "b2a1r"]);
    }

    #[test]
    fn test_generate_pawn_moves_en_passant_capture() {
        let moves = pawn_moves("7k/8/8/6pP/8/8/8/K7 w - g6", Square::H5);
        let ep = Move::new(
            Square::H5,
            Square::G6,
            Some(Piece::BlackPawn),
            None,
            true,
            false,
            false,
        );
        assert!(moves.contains(&ep));
        assert_eq!(moves.len(), 2);
        let expired = pawn_moves("7k/8/8/6pP/8/8/8/K7 w - -", Square::H5);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].to_sq(), Square::H6);
    }

    #[test]
    fn en_passant_requires_an_opposing_pawn_on_the_capture_square() {
        for fen in [
            "7k/8/8/7P/8/8/8/K7 w - g6",
            "7k/8/8/6rP/8/8/8/K7 w - g6",
            "7k/8/8/6PP/8/8/8/K7 w - g6",
        ] {
            assert!(
                !Position::from_fen(fen)
                    .unwrap()
                    .legal_moves()
                    .any(|mv| mv.en_passant()),
                "{}",
                fen
            );
        }
    }

    #[test]
    fn capturing_a_checker_on_the_back_rank_requires_promotion() {
        let moves = pawn_moves("r6k/1P6/8/8/8/8/8/K7 w - -", Square::B7);
        let mut names: Vec<_> = moves.iter().map(Move::to_string).collect();
        names.sort();
        assert_eq!(names, ["b7a8b", "b7a8n", "b7a8q", "b7a8r"]);
    }

    #[test]
    fn test_c3b4_captures_pinning_bishop() {
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/1b1P4/2P5/PP2PPPP/RNBQKBNR w KQkq -";
        let pos = Position::from_fen(fen).unwrap();
        assert!(!pos.board.is_king_in_check(pos.side_to_move));
        let mv = Move::new(
            Square::C3,
            Square::B4,
            Some(Piece::BlackBishop),
            None,
            false,
            false,
            false,
        );
        assert_eq!(pawn_moves(fen, Square::C3), [mv]);
    }
}
