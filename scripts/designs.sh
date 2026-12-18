# Sourced by the other scripts: the two versions of the component.
# 2018: the design submitted for the course, with the 2026 fixes.
# 2026: the rewrite in ottimizzazione.vhd (same entity and ports).
DIR=project_reti_logiche/project_reti_logiche.srcs/sources_1/new
source_of() {
  case "$1" in
    2018) echo "$DIR/project_reti_logiche.vhd" ;;
    2026) echo "$DIR/ottimizzazione.vhd" ;;
    *) echo "unknown design $1 (use 2018 or 2026)" >&2; exit 2 ;;
  esac
}
DESIGNS="${DESIGNS:-2018 2026}"
