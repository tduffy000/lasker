use super::{
    board::Board,
    constants::{BLACK_PAWN_DIAGONALS, DIRECTIONS, WHITE_PAWN_DIAGONALS},
    position::Position,
    r#move::{Move, MoveList},
    types::{Color, Direction, Piece, PieceType, Square},
    utils,
};

fn move_alleviates_check(board: &Board, side_to_move: &Color, m: &Move) -> bool {
    let mut future_board = board.clone();
    if future_board.sq_taken_by_color(m.to_sq(), side_to_move.opposing()) {
        future_board.remove_piece(m.to_sq()).unwrap();
    }
    future_board.move_piece(m.from_sq(), m.to_sq()).unwrap();
    !future_board.is_king_in_check(*side_to_move)
}

/// When in check, add pawn captures on checker squares that may have been missed by the normal diagonal loop.
pub fn add_pawn_captures_of_checkers(position: &Position, moves: &mut MoveList) {
    if !position.board.is_king_in_check(position.side_to_move) {
        return;
    }
    let opposing = position.side_to_move.opposing();
    let mut checker_squares = Vec::<Square>::new();
    for piece in position.board.pieces(opposing) {
        for sq in position.board.bitboard(piece) {
            let mut b = position.board.clone();
            let _ = b.remove_piece(sq);
            if !b.is_king_in_check(position.side_to_move) {
                checker_squares.push(sq);
            }
        }
    }
    let diags = match position.side_to_move {
        Color::White => WHITE_PAWN_DIAGONALS,
        Color::Black => BLACK_PAWN_DIAGONALS,
    };
    for pawn_sq in position.board.bitboard(Piece::of(PieceType::Pawn, position.side_to_move)) {
        for dir in diags.iter().copied() {
            let diag_no = pawn_sq + (dir as i8);
            if diag_no >= 0 {
                let diag_sq = Square::from_mailbox_no(diag_no);
                if checker_squares.contains(&diag_sq) {
                    let captured = position.board.piece(&diag_sq);
                    let mv = Move::new(pawn_sq, diag_sq, captured, None, false, false, false);
                    if move_alleviates_check(&position.board, &position.side_to_move, &mv)
                        && !moves.contains(&mv)
                    {
                        moves.push(mv);
                    }
                }
            }
        }
    }
}

// TODO: re-merge this with generate moves, caller doesn't care what piece it is
pub fn generate_pawn_moves(position: &Position, sq: Square, moves: &mut MoveList) {
    let promo_piece = Piece::of(PieceType::Queen, position.side_to_move);
    let ep_captured = Piece::of(PieceType::Pawn, position.side_to_move.opposing());
    let fwd_mailbox_no = sq + position.side_to_move.pawn_push_dir() as i8;

    let is_check = position.board.is_king_in_check(position.side_to_move);

    if position.board.is_square_pinned(&sq) & !is_check {
        return;
    }

    // pawn start
    if sq.rank() == position.side_to_move.pawn_start_rank() {
        let sq_2_in_front =
            Square::from_mailbox_no(sq + 2 * position.side_to_move.pawn_push_dir() as i8);

        if (!position
            .board
            .sq_taken(Square::from_mailbox_no(fwd_mailbox_no)))
            & (!position.board.sq_taken(sq_2_in_front))
        {
            let move_to_make = Move::new(sq, sq_2_in_front, None, None, false, true, false);
            if is_check {
                if move_alleviates_check(&position.board, &position.side_to_move, &move_to_make) {
                    moves.push(move_to_make);
                }
            } else {
                moves.push(move_to_make);
            }
        }
    }

    // normal forward & promotion
    if fwd_mailbox_no >= 0 {
        let fwd_sq = Square::from_mailbox_no(fwd_mailbox_no);
        let promoted = if sq.rank() == position.side_to_move.pawn_promo_rank() {
            Some(promo_piece)
        } else {
            None
        };

        let move_to_make = Move::new(sq, fwd_sq, None, promoted, false, false, false);

        if !position.board.sq_taken(fwd_sq) {
            if is_check {
                if move_alleviates_check(&position.board, &position.side_to_move, &move_to_make) {
                    moves.push(move_to_make);
                }
            } else {
                moves.push(move_to_make);
            }
        }
    }

    for dir in position.side_to_move.pawn_diagonals() {
        let diag_mailbox_no = sq + *dir as i8;
        if diag_mailbox_no >= 0 {
            let diag_sq = Square::from_mailbox_no(diag_mailbox_no);
            if position
                .board
                .sq_taken_by_color(diag_sq, position.side_to_move.opposing())
            {
                let captured = position.board.piece(&diag_sq);
                let promoted = if sq.rank() == position.side_to_move.pawn_promo_rank() {
                    Some(promo_piece)
                } else {
                    None
                };
                let move_to_make = Move::new(sq, diag_sq, captured, promoted, false, false, false);
                if is_check {
                    if move_alleviates_check(&position.board, &position.side_to_move, &move_to_make)
                    {
                        moves.push(move_to_make);
                    }
                } else {
                    moves.push(move_to_make);
                }
            } else {
                // En passant: we land on the ep square (the square the opponent's pawn passed over).
                // It can be our diagonal square (white d5->e6: diag_sq=e6=ep) or one step from it:
                // white e3->d3 or black e5->d3: we attack d4, land on d3 = d4+South.
                // white d5->e6: we attack e5, land on e6 = e5+North.
                if let Some(ep_sq) = position.en_passant {
                    let ep_target = if diag_sq == ep_sq {
                        Some(ep_sq)
                    } else {
                        let one_north = diag_sq + Direction::North as i8;
                        let one_south = diag_sq + Direction::South as i8;
                        if one_north >= 0 && Square::from_mailbox_no(one_north) == ep_sq {
                            Some(ep_sq)
                        } else if one_south >= 0 && Square::from_mailbox_no(one_south) == ep_sq {
                            Some(ep_sq)
                        } else {
                            None
                        }
                    };
                    if let Some(ep_target) = ep_target {
                        let ep_move =
                            Move::new(sq, ep_target, Some(ep_captured), None, true, false, false);
                        if is_check {
                            if move_alleviates_check(
                                &position.board,
                                &position.side_to_move,
                                &ep_move,
                            ) {
                                moves.push(ep_move);
                            }
                        } else {
                            moves.push(ep_move);
                        }
                    }
                }
            }
        }
    }
}

/// When in check, is_square_pinned is true for every piece (removing any piece leaves king attacked).
/// So we must not skip "pinned" squares when in check; we generate moves and filter by move_alleviates_check.
fn recur_sliding_legal(
    board: &Board,
    side_to_move: Color,
    dirs: &[Direction],
    moves: &mut MoveList,
    sq: Square,
    depth: i8,
) {
    let mut to_search = vec![];
    for dir in dirs {
        let mailbox_no = sq + (*dir as i8 * depth);
        if mailbox_no >= 0 {
            let other_sq = Square::from_mailbox_no(mailbox_no);
            if !board.sq_taken_by_color(other_sq, side_to_move) {
                let captured = board.piece(&other_sq);
                let mv = Move::new(sq, other_sq, captured, None, false, false, false);
                if move_alleviates_check(board, &side_to_move, &mv) {
                    moves.push(mv);
                }
                if captured.is_none() {
                    to_search.push(*dir);
                }
            }
        }
    }
    if !to_search.is_empty() {
        recur_sliding_legal(board, side_to_move, &to_search, moves, sq, depth + 1);
    }
}

// TODO: figure out how this can return MoveList as opposed to mutating it
pub fn generate_moves(position: &Position, piece: Piece, sq: Square, moves: &mut MoveList) {
    let is_check = position.board.is_king_in_check(position.side_to_move);
    // When in check, is_square_pinned is true for every piece; only skip when not in check and pinned.
    if position.board.is_square_pinned(&sq) && !is_check {
        return;
    }

    if piece.can_slide() {
        let dirs = &DIRECTIONS[piece.attack_direction_idx()].to_vec();
        let color = piece.color();
        if is_check {
            recur_sliding_legal(
                &position.board,
                position.side_to_move,
                dirs,
                moves,
                sq,
                1,
            );
        } else {
            utils::recur_move_search(&position.board, color, dirs, moves, sq, 1);
        }
    }

    if piece.piece_type() == PieceType::Knight {
        let dirs = &DIRECTIONS[piece.attack_direction_idx()];
        for dir in dirs {
            let target_sq_mailbox_no = sq + *dir as i8;
            if target_sq_mailbox_no >= 0 {
                let other_sq = Square::from_mailbox_no(target_sq_mailbox_no);
                if !position.board.sq_taken_by_color(other_sq, piece.color()) {
                    let captured = position.board.piece(&other_sq);
                    let mv = Move::new(sq, other_sq, captured, None, false, false, false);
                    if !is_check || move_alleviates_check(&position.board, &position.side_to_move, &mv) {
                        moves.push(mv);
                    }
                }
            }
        }
    }

    if piece.piece_type() == PieceType::King {
        let dirs = &DIRECTIONS[piece.attack_direction_idx()];
        for dir in dirs {
            let target_sq_mailbox_no = sq + *dir as i8;
            if target_sq_mailbox_no >= 0 {
                let other_sq = Square::from_mailbox_no(target_sq_mailbox_no);
                if !position.board.sq_taken_by_color(other_sq, piece.color())
                    & !position
                        .board
                        .is_square_attacked(other_sq, piece.opposing_color())
                {
                    let captured = position.board.piece(&other_sq);
                    let mv = Move::new(sq, other_sq, captured, None, false, false, false);
                    if !is_check || move_alleviates_check(&position.board, &position.side_to_move, &mv) {
                        moves.push(mv);
                    }
                }
            }
        }

        if is_check {
            return; // castling is illegal when in check
        }
        let rights = position.castling_permissions;
        let (home, kingside, queenside, [a, b, c, d, f, g, h]) = match piece.color() {
            Color::White => (
                Square::E1,
                rights.white_kingside(),
                rights.white_queenside(),
                [Square::A1, Square::B1, Square::C1, Square::D1, Square::F1, Square::G1, Square::H1],
            ),
            Color::Black => (
                Square::E8,
                rights.black_kingside(),
                rights.black_queenside(),
                [Square::A8, Square::B8, Square::C8, Square::D8, Square::F8, Square::G8, Square::H8],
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

    #[test]
    fn test_generate_pawn_moves_pawn_start() {
        // white pawn start
        let white_pos = Position::default();
        let white_moves = &mut MoveList::empty();

        generate_pawn_moves(&white_pos, Square::A2, white_moves);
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
        let black_moves = &mut MoveList::empty();

        generate_pawn_moves(&black_pos, Square::E7, black_moves);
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
        let a2_moves = &mut MoveList::empty();

        generate_pawn_moves(&a2_blocked_pos, Square::A2, a2_moves);
        assert_eq!(a2_moves.count(), 0);

        // forward move with blocker
        let d5_blocked_fen = "rnbqk1nr/ppp2ppp/4p3/3pP2Q/3P4/b1N2P2/PPP3PP/R1B1KBNR b KQkq -";
        let d5_blocked_pos = Position::from_fen(d5_blocked_fen).unwrap();
        let d5_moves = &mut MoveList::empty();

        generate_pawn_moves(&d5_blocked_pos, Square::D5, d5_moves);
        assert_eq!(d5_moves.count(), 0);
    }

    #[test]
    fn test_generate_pawn_moves_respect_pin() {
        // pawn start attempt with pin
        let f7_pinned_fen = "rnbqk1nr/ppp2ppp/4p3/3p3Q/3PP3/b1N5/PPP2PPP/R1B1KBNR b KQkq -";
        let f7_pinned_pos = Position::from_fen(f7_pinned_fen).unwrap();
        let f7_moves = &mut MoveList::empty();

        generate_pawn_moves(&f7_pinned_pos, Square::F7, f7_moves);
        assert_eq!(f7_moves.count(), 0);

        // forward move respect pin
        let c3_pinned_fen = "rnbqk1nr/ppp2ppp/4p3/b2NP2Q/3P4/2P2P2/PP4PP/R1B1KBNR w KQkq -";
        let c3_pinned_pos = Position::from_fen(c3_pinned_fen).unwrap();
        let c3_moves = &mut MoveList::empty();

        generate_pawn_moves(&c3_pinned_pos, Square::C3, c3_moves);
        assert_eq!(c3_moves.count(), 0);
    }

    #[test]
    fn test_pawn_blocks_check_pawn_start() {
        let fen = "rnbqkbnr/ppp1pppp/8/3p4/Q1P5/8/PP1PPPPP/RNB1KBNR b KQkq -";
        let pos = Position::from_fen(fen).unwrap();

        let c7_moves = &mut MoveList::empty();
        let b7_moves = &mut MoveList::empty();

        generate_pawn_moves(&pos, Square::B7, b7_moves);
        generate_pawn_moves(&pos, Square::C7, c7_moves);

        assert_eq!(c7_moves.count(), 1);
        assert_eq!(b7_moves.count(), 1);

        // TODO: add diagonal test cases
    }

    #[test]
    fn test_pawn_blocks_check_promo() {
        let ok_fen = "8/8/8/8/8/8/5p2/1K1k3R b - -";
        let ok_pos = Position::from_fen(ok_fen).unwrap();

        let ok_moves = &mut MoveList::empty();
        generate_pawn_moves(&ok_pos, Square::F2, ok_moves);

        assert_eq!(ok_moves.count(), 4, "all four promotions block the rook");

        let not_ok_fen = "8/8/8/8/8/2K5/5p2/R2k4 b - -";
        let not_ok_pos = Position::from_fen(not_ok_fen).unwrap();

        let not_ok_moves = &mut MoveList::empty();
        generate_pawn_moves(&not_ok_pos, Square::F2, not_ok_moves);

        assert_eq!(not_ok_moves.count(), 0);
    }

    #[test]
    fn test_pawn_blocks_check_capture() {
        let non_checking_piece_capture_se_diag_fen = "8/8/8/8/8/2K5/5p2/R2k2N1 b - -";
        let non_checking_piece_capture_sw_diag_fen = "8/8/8/8/8/2K5/5p2/R2kN3 b - -";
        let se_pos = Position::from_fen(non_checking_piece_capture_se_diag_fen).unwrap();
        let sw_pos = Position::from_fen(non_checking_piece_capture_sw_diag_fen).unwrap();

        let se_moves = &mut MoveList::empty();
        let sw_moves = &mut MoveList::empty();
        generate_pawn_moves(&se_pos, Square::F2, se_moves);
        generate_pawn_moves(&sw_pos, Square::F2, sw_moves);

        assert_eq!(se_moves.count(), 0);
        assert_eq!(sw_moves.count(), 0);
    }

    fn pawn_moves(fen: &str, from: Square) -> Vec<Move> {
        let pos = Position::from_fen(fen).unwrap();
        let mut moves = MoveList::empty();
        generate_pawn_moves(&pos, from, &mut moves);
        moves.collect()
    }

    #[test]
    fn test_generate_pawn_moves_forward() {
        let moves = pawn_moves("7k/8/8/8/4P3/8/8/K7 w - -", Square::E4);
        assert_eq!(moves, [Move::new(Square::E4, Square::E5, None, None, false, false, false)]);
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
        assert_eq!(moves, [Move::new(
            Square::D5, Square::E4, Some(Piece::WhiteKnight), None, false, false, false,
        )]);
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
            Square::H5, Square::G6, Some(Piece::BlackPawn), None, true, false, false,
        );
        assert!(moves.contains(&ep));
        assert_eq!(moves.len(), 2);
        let expired = pawn_moves("7k/8/8/6pP/8/8/8/K7 w - -", Square::H5);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].to_sq(), Square::H6);
    }

    #[test]
    fn test_c3b4_captures_pinning_bishop() {
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/1b1P4/2P5/PP2PPPP/RNBQKBNR w KQkq -";
        let pos = Position::from_fen(fen).unwrap();
        assert!(!pos.board.is_king_in_check(pos.side_to_move));
        assert!(pos.board.is_square_pinned(&Square::C3));
        let mv = Move::new(
            Square::C3, Square::B4, Some(Piece::BlackBishop), None, false, false, false,
        );
        assert!(move_alleviates_check(&pos.board, &pos.side_to_move, &mv));
    }
}
