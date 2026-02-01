#!/bin/bash
# verify perft numbers (positions from https://www.chessprogramming.org/Perft_Results)
# reference: https://github.com/official-stockfish/Stockfish/blob/master/tests/perft.sh

error() {
  echo "perft testing failed on line $1"
  exit 1
}
trap 'error ${LINENO}' ERR

echo "perft testing started"

cd "$(dirname "$0")/.."
cat << 'EOF' > perft.exp
set timeout 10
lassign $argv depth result
spawn ./target/debug/lasker
send "position startpos\ngo perft $depth\n"
expect "total nodes searched: $result"
send "quit\n"
expect eof
EOF

expect perft.exp 2 400 > /dev/null
expect perft.exp 3 8902 > /dev/null
expect perft.exp 4 197281 > /dev/null
expect perft.exp 5 4865609 > /dev/null

rm -f perft.exp
echo "perft testing OK"
