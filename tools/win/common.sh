POMAR_REPO="FernandoHaeser/pomar"
POMAR_TEST_DIR="C:/pomar-teste"
POMAR_TEST_CONFIG="$POMAR_TEST_DIR/config.json"

fail() {
  echo "error: $1" >&2
  exit 1
}
