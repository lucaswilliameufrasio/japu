#!/usr/bin/env bash
# Instalador do Japu para Linux GNU (x86_64 e aarch64) e macOS (arm64 e x86_64).
# Compatível com o bash 3.2 do macOS.
set -euo pipefail
umask 022

AGENT_BROWSER_VERSION="0.45.1"
AXE_CORE_VERSION="4.14.1"
DEFAULT_RELEASE_VERSION="v0.3.0"
RELEASE_BASE_URL="https://github.com/lucaswilliameufrasio/japu/releases/download"

# Packages published on registry.npmjs.org. The archives and the extracted files
# are pinned; update all hashes together when bumping a version.
AGENT_X64_TGZ_SHA256="1ef2edd9df1c5522ccc9b2d68ce3469e17815205025ca41929aee6291a74f7a6"
AGENT_ARM64_TGZ_SHA256="1d3443581d2c1e6d8e25841235c8c32c22e4a6beb14be83df0400f4148e100a0"
AGENT_X64_BIN_SHA256="02a8212b11c45807eea77cee4dd3cd394f5b7574106d3b7f9d289fc23b934603"
AGENT_ARM64_BIN_SHA256="dfb777dc8730ed24ddbb9f832265307d3027c302660a04bd6c83f60fc7dc78c3"
AGENT_DARWIN_ARM64_TGZ_SHA256="3b7c1c18aaef89fb0f4c0753a175357e7eec76a0b825db81ba573392095a931d"
AGENT_DARWIN_X64_TGZ_SHA256="31d7a4e26ff66ca5a88ae8ae524cc96d707f32cfc9cbf8a990523f5666cb2cae"
AGENT_DARWIN_ARM64_BIN_SHA256="2d066f18d715ef7e89eb5bd4026cd2a266e9532c9e1dcd07fe018bdf87183fc7"
AGENT_DARWIN_X64_BIN_SHA256="8bedfd15ffc822f171ea835272d2afb0524489ecbf1204ea4d52d8c8dcf17e7b"
AXE_TGZ_SHA256="e6b0ce02b84d892e2e33e403485e7f3d6c29e2be6df65daf44d89ba564139745"
AXE_MIN_SHA256="29348999450cdf2849a8e70b7912fc2da85a849da39c0d0d5394f51d4a9ed95c"

usage() {
    cat <<'EOF'
Uso: scripts/install.sh [OPÇÕES]

Instala o runtime do Japu (agent-browser 0.45.1 e axe-core 4.14.1) e,
quando aplicável, a CLI japu em Linux GNU (x86_64, aarch64) ou macOS
(arm64, x86_64).

Layout padrão:
  CLI:     $HOME/.local/share/japu/bin/japu
  runtime: $HOME/.local/share/japu/runtime
  link:    $HOME/.local/bin/japu -> .../bin/japu

Opções:
  --runtime-only            Instala apenas o runtime (sem CLI nem link).
  --prefix DIR              Raiz de instalação (padrão: $HOME/.local/share/japu).
  --bin-dir DIR             Diretório do link da CLI (padrão $HOME/.local/bin).
  --link                    Com --runtime-only, cria o link se PREFIX/bin/japu existir.
  --cargo                   Runtime para Cargo: instala apenas o runtime no
                            prefixo padrão, sem tocar na CLI.
  --homebrew [PREFIX]       Runtime para Homebrew: instala em PREFIX/libexec/runtime
                            (PREFIX padrão: $HOMEBREW_PREFIX).
  --binary ARQ              Instala a CLI a partir de um binário release local.
  --binary-sha256 HEX       Verifica o SHA-256 do binário da CLI.
  --release VERSÃO          Baixa japu-{linux,macos}-{x86_64,aarch64} da release
                            (padrão: v0.3.0). Exige --binary-sha256 ou
                            o asset <url>.sha256 publicado junto ao binário.
  --source DIR              Instala a CLI com cargo install --locked --path DIR.
  -h, --help                Mostra esta ajuda.
EOF
}

die() {
    printf 'japu-install: %s\n' "$*" >&2
    exit 1
}

info() {
    printf 'japu-install: %s\n' "$*" >&2
}

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "comando obrigatório não encontrado: $1"
}

path_real() {
    # GNU realpath -m accepts missing paths; BSD realpath (macOS) does not.
    if realpath -m -- / >/dev/null 2>&1; then
        realpath -m -- "$1"
    else
        realpath -- "$1" 2>/dev/null || printf '%s' "$1"
    fi
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -- "$1"
    else
        shasum -a 256 -- "$1"
    fi
}

validate_sha256() {
    local value="$1"
    [[ "$value" =~ ^[0-9a-fA-F]{64}$ ]] || die "SHA-256 inválido: $value"
    printf '%s' "$value" | tr 'A-F' 'a-f'
}

verify_sha256() {
    local file="$1" expected="$2" actual
    [[ -f "$file" ]] || die "arquivo ausente: $file"
    actual="$(sha256_of "$file")"
    actual="${actual%% *}"
    [[ "$actual" == "$expected" ]] ||
        die "SHA-256 divergente para $file (esperado $expected, obtido $actual)"
}

download_file() {
    local url="$1" output="$2"
    curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
        --retry 2 --retry-delay 1 --connect-timeout 15 --max-time 600 \
        -o "$output" "$url" || die "falha ao baixar $url"
}

check_dir_components() {
    local base="$1" p part
    shift
    p="$base"
    if [[ -L "$p" ]]; then
        die "não sigo nem sobrescrevo link simbólico: $p"
    fi
    if [[ -e "$p" && ! -d "$p" ]]; then
        die "caminho não é diretório: $p"
    fi
    for part in "$@"; do
        p="${base%/}/$part"
        if [[ -L "$p" ]]; then
            die "não sigo nem sobrescrevo link simbólico: $p"
        fi
        if [[ -e "$p" && ! -d "$p" ]]; then
            die "caminho não é diretório: $p"
        fi
    done
}

check_file_target() {
    local path="$1"
    if [[ -L "$path" ]]; then
        die "destino é link simbólico; não sobrescrevo: $path"
    fi
    if [[ -e "$path" && ! -f "$path" ]]; then
        die "destino não é arquivo regular: $path"
    fi
}

preflight_symlink() {
    local target="$1" link="$2" parent existing existing_abs existing_real target_real
    parent="$(dirname -- "$link")"
    if [[ -e "$parent" && ! -d "$parent" ]]; then
        die "destino pai não é diretório: $parent"
    fi
    if [[ -L "$link" ]]; then
        existing="$(readlink -- "$link")" || die "não foi possível ler o link $link"
        if [[ "$existing" == /* ]]; then
            existing_abs="$existing"
        else
            existing_abs="$parent/$existing"
        fi
        existing_real="$(path_real "$existing_abs")"
        target_real="$(path_real "$target")"
        if [[ "$existing_real" != "$target_real" ]]; then
            die "não sobrescrevo link externo: $link -> $existing"
        fi
    elif [[ -e "$link" ]]; then
        die "destino já existe e não é um link gerenciado: $link"
    fi
}

safe_mkdirs() {
    local base="$1" p part
    shift
    p="$base"
    if [[ -L "$p" ]]; then
        die "não sigo nem sobrescrevo link simbólico: $p"
    fi
    if [[ -e "$p" ]]; then
        [[ -d "$p" ]] || die "caminho não é diretório: $p"
    else
        mkdir -p -- "$p" || die "não foi possível criar $p"
        [[ ! -L "$p" && -d "$p" ]] || die "não foi possível confirmar o diretório $p"
    fi
    for part in "$@"; do
        p="${base%/}/$part"
        if [[ -L "$p" ]]; then
            die "não sigo nem sobrescrevo link simbólico: $p"
        fi
        if [[ -e "$p" ]]; then
            [[ -d "$p" ]] || die "caminho não é diretório: $p"
        else
            mkdir -- "$p" || die "não foi possível criar $p"
            chmod 0755 "$p"
        fi
    done
}

safe_symlink() {
    local target="$1" link="$2" parent
    parent="$(dirname -- "$link")"
    if [[ ! -e "$parent" ]]; then
        mkdir -p -- "$parent" || die "não foi possível criar $parent"
    elif [[ ! -d "$parent" ]]; then
        die "destino pai não é diretório: $parent"
    fi
    preflight_symlink "$target" "$link"
    if [[ -L "$link" ]]; then
        return 0
    fi
    ln -s -- "$target" "$link" || die "não foi possível criar o link $link"
}

install_file() {
    local src="$1" dest="$2" mode="$3" dir tmp
    dir="$(dirname -- "$dest")"
    if [[ -L "$dest" ]]; then
        die "destino é link simbólico; não sobrescrevo: $dest"
    fi
    if [[ -e "$dest" && ! -f "$dest" ]]; then
        die "destino não é arquivo regular: $dest"
    fi
    tmp="$(mktemp "$dir/.japu-install.XXXXXX")" || die "não foi possível criar temporário em $dir"
    if ! cp -- "$src" "$tmp" || ! chmod "$mode" "$tmp"; then
        rm -f -- "$tmp"
        die "não foi possível preparar $dest"
    fi
    if [[ -L "$dest" ]]; then
        rm -f -- "$tmp"
        die "destino virou link simbólico; não sobrescrevo: $dest"
    fi
    # $dest was checked above: absent or a regular file, never a directory.
    if ! mv -f -- "$tmp" "$dest"; then
        rm -f -- "$tmp"
        die "não foi possível instalar $dest"
    fi
}

RUNTIME_ONLY=0
LINK=0
HOMEBREW_MODE=0
HOMEBREW_ROOT="${HOMEBREW_PREFIX:-}"
PREFIX=""
BIN_DIR_ARG=""
BINARY_PATH=""
BINARY_SHA256=""
RELEASE_VERSION=""
RELEASE_SELECTED=0
SOURCE_DIR=""

while (($# > 0)); do
    case "$1" in
        -h | --help)
            usage
            exit 0
            ;;
        --runtime-only)
            RUNTIME_ONLY=1
            shift
            ;;
        --prefix)
            (($# >= 2)) || die "--prefix exige um diretório"
            PREFIX="$2"
            shift 2
            ;;
        --prefix=*)
            PREFIX="${1#*=}"
            shift
            ;;
        --bin-dir)
            (($# >= 2)) || die "--bin-dir exige um diretório"
            BIN_DIR_ARG="$2"
            shift 2
            ;;
        --bin-dir=*)
            BIN_DIR_ARG="${1#*=}"
            shift
            ;;
        --link)
            LINK=1
            shift
            ;;
        --cargo)
            RUNTIME_ONLY=1
            shift
            ;;
        --homebrew | --homebrew-prefix)
            HOMEBREW_MODE=1
            if (($# >= 2)) && [[ "${2#-}" == "$2" ]]; then
                HOMEBREW_ROOT="$2"
                shift 2
            else
                shift
            fi
            ;;
        --homebrew=*)
            HOMEBREW_MODE=1
            HOMEBREW_ROOT="${1#*=}"
            shift
            ;;
        --binary)
            (($# >= 2)) || die "--binary exige um arquivo"
            BINARY_PATH="$2"
            shift 2
            ;;
        --binary=*)
            BINARY_PATH="${1#*=}"
            shift
            ;;
        --binary-sha256)
            (($# >= 2)) || die "--binary-sha256 exige um hash"
            BINARY_SHA256="$2"
            shift 2
            ;;
        --binary-sha256=*)
            BINARY_SHA256="${1#*=}"
            shift
            ;;
        --release)
            (($# >= 2)) || die "--release exige uma versão/tag"
            RELEASE_VERSION="$2"
            shift 2
            ;;
        --release=*)
            RELEASE_VERSION="${1#*=}"
            shift
            ;;
        --source)
            (($# >= 2)) || die "--source exige um diretório"
            SOURCE_DIR="$2"
            shift 2
            ;;
        --source=*)
            SOURCE_DIR="${1#*=}"
            shift
            ;;
        --)
            shift
            break
            ;;
        *)
            die "opção desconhecida: $1 (use --help)"
            ;;
    esac
done
(($# == 0)) || die "argumentos inesperados: $*"

[[ -n "${HOME:-}" ]] || die "HOME não está definido"
[[ "$HOME" == /* ]] || die "HOME deve ser um caminho absoluto"

if ((HOMEBREW_MODE)); then
    [[ -n "$HOMEBREW_ROOT" ]] || die "--homebrew exige PREFIX ou HOMEBREW_PREFIX definido"
    [[ -z "$PREFIX" ]] || die "use --prefix ou --homebrew, não ambos"
    RUNTIME_ONLY=1
    while [[ "$HOMEBREW_ROOT" == */ && "$HOMEBREW_ROOT" != / ]]; do HOMEBREW_ROOT="${HOMEBREW_ROOT%/}"; done
    [[ "$HOMEBREW_ROOT" == /* ]] || die "prefixo do Homebrew deve ser absoluto"
    [[ "$HOMEBREW_ROOT" != / ]] || die "prefixo do Homebrew inválido: /"
    PREFIX="$HOMEBREW_ROOT/libexec"
fi

if [[ -z "$PREFIX" ]]; then
    PREFIX="$HOME/.local/share/japu"
fi
while [[ "$PREFIX" == */ && "$PREFIX" != / ]]; do PREFIX="${PREFIX%/}"; done
[[ "$PREFIX" == /* ]] || die "--prefix deve ser um caminho absoluto"
[[ "$PREFIX" != / ]] || die "--prefix inválido: /"

BIN_DIR="${BIN_DIR_ARG:-$HOME/.local/bin}"
while [[ "$BIN_DIR" == */ && "$BIN_DIR" != / ]]; do BIN_DIR="${BIN_DIR%/}"; done
[[ "$BIN_DIR" == /* ]] || die "--bin-dir deve ser um caminho absoluto"
[[ "$BIN_DIR" != / ]] || die "--bin-dir inválido: /"

CLI_SOURCES=0
if [[ -n "$BINARY_PATH" ]]; then CLI_SOURCES=$((CLI_SOURCES + 1)); fi
if [[ -n "$RELEASE_VERSION" ]]; then CLI_SOURCES=$((CLI_SOURCES + 1)); fi
if [[ -n "$SOURCE_DIR" ]]; then CLI_SOURCES=$((CLI_SOURCES + 1)); fi

if ((RUNTIME_ONLY)); then
    ((CLI_SOURCES == 0)) || die "--runtime-only/--cargo/--homebrew não aceitam --binary, --release ou --source"
    [[ -z "$BINARY_SHA256" ]] || die "--binary-sha256 exige instalação da CLI"
    if ((LINK)); then
        [[ ! -L "$PREFIX/bin/japu" && -f "$PREFIX/bin/japu" && -x "$PREFIX/bin/japu" ]] ||
            die "--link requer $PREFIX/bin/japu executável e regular"
    fi
else
    ((CLI_SOURCES <= 1)) || die "escolha apenas uma fonte da CLI: --binary, --release ou --source"
    if ((CLI_SOURCES == 0)); then
        RELEASE_VERSION="$DEFAULT_RELEASE_VERSION"
        RELEASE_SELECTED=1
    fi
    [[ -z "$SOURCE_DIR" || -z "$BINARY_SHA256" ]] || die "--binary-sha256 não se aplica a --source"
    if [[ -n "$RELEASE_VERSION" ]]; then
        RELEASE_SELECTED=1
        [[ "$RELEASE_VERSION" =~ ^[A-Za-z0-9._-]+$ && "$RELEASE_VERSION" != *..* ]] ||
            die "versão de release inválida: $RELEASE_VERSION"
    fi
fi

if [[ -n "$BINARY_SHA256" ]]; then
    BINARY_SHA256="$(validate_sha256 "$BINARY_SHA256")"
fi

# Plataforma: Linux GNU (glibc) ou macOS.
OS_NAME="$(uname -s)"
case "$OS_NAME/$(uname -m)" in
    Linux/x86_64 | Linux/amd64)
        ARCH="x64"
        RELEASE_ARCH="x86_64"
        AGENT_PKG_NAME="cli-linux-x64-gnu"
        AGENT_TGZ_SHA256="$AGENT_X64_TGZ_SHA256"
        AGENT_BIN_SHA256="$AGENT_X64_BIN_SHA256"
        ;;
    Linux/aarch64 | Linux/arm64)
        ARCH="arm64"
        RELEASE_ARCH="aarch64"
        AGENT_PKG_NAME="cli-linux-arm64-gnu"
        AGENT_TGZ_SHA256="$AGENT_ARM64_TGZ_SHA256"
        AGENT_BIN_SHA256="$AGENT_ARM64_BIN_SHA256"
        ;;
    Darwin/arm64)
        ARCH="arm64"
        RELEASE_ARCH="aarch64"
        AGENT_PKG_NAME="cli-darwin-arm64"
        AGENT_TGZ_SHA256="$AGENT_DARWIN_ARM64_TGZ_SHA256"
        AGENT_BIN_SHA256="$AGENT_DARWIN_ARM64_BIN_SHA256"
        ;;
    Darwin/x86_64)
        ARCH="x64"
        RELEASE_ARCH="x86_64"
        AGENT_PKG_NAME="cli-darwin-x64"
        AGENT_TGZ_SHA256="$AGENT_DARWIN_X64_TGZ_SHA256"
        AGENT_BIN_SHA256="$AGENT_DARWIN_X64_BIN_SHA256"
        ;;
    *)
        die "plataforma não suportada: $OS_NAME $(uname -m) (use Linux GNU ou macOS)"
        ;;
esac

if [[ "$OS_NAME" == "Linux" ]]; then
    PLATFORM="linux"
    PLATFORM_LABEL="Linux GNU"
    GNU_GLIBC=0
    if command -v getconf >/dev/null 2>&1 && getconf GNU_LIBC_VERSION >/dev/null 2>&1; then
        GNU_GLIBC=1
    elif ldd --version 2>&1 | head -n 1 | grep -Eqi 'GNU libc|GLIBC'; then
        GNU_GLIBC=1
    fi
    ((GNU_GLIBC == 1)) || die "suportado apenas Linux GNU com glibc"
    require_cmd sha256sum
else
    PLATFORM="macos"
    PLATFORM_LABEL="macOS"
    [[ -x /usr/bin/sandbox-exec ]] || die "sandbox-exec ausente; o Japu exige Seatbelt no macOS"
    require_cmd shasum
fi

require_cmd curl
require_cmd tar
require_cmd realpath
require_cmd readlink
require_cmd mktemp
require_cmd cp
require_cmd mv
require_cmd rm
require_cmd ln
require_cmd mkdir
require_cmd chmod
require_cmd dirname
require_cmd uname
require_cmd awk
require_cmd grep
require_cmd head
if [[ -n "$SOURCE_DIR" ]]; then
    require_cmd cargo
    [[ -d "$SOURCE_DIR" ]] || die "diretório --source não encontrado: $SOURCE_DIR"
fi

AGENT_TGZ_URL="https://registry.npmjs.org/@agent-browser/${AGENT_PKG_NAME}/-/${AGENT_PKG_NAME}-${AGENT_BROWSER_VERSION}.tgz"
AXE_TGZ_URL="https://registry.npmjs.org/axe-core/-/axe-core-${AXE_CORE_VERSION}.tgz"
AGENT_REL="runtime/node_modules/@agent-browser/${AGENT_PKG_NAME}/bin/agent-browser"
AXE_REL="runtime/node_modules/axe-core/axe.min.js"
AGENT_DEST="$PREFIX/$AGENT_REL"
AXE_DEST="$PREFIX/$AXE_REL"
CLI_DEST="$PREFIX/bin/japu"
BIN_LINK="$BIN_DIR/japu"
CREATE_BIN_LINK=0
if ((!RUNTIME_ONLY || LINK)); then CREATE_BIN_LINK=1; fi

# Verificação prévia: nada é escrito antes de validar todos os destinos.
check_dir_components "$PREFIX" \
    runtime \
    runtime/node_modules \
    runtime/node_modules/@agent-browser \
    "runtime/node_modules/@agent-browser/$AGENT_PKG_NAME" \
    "runtime/node_modules/@agent-browser/$AGENT_PKG_NAME/bin" \
    runtime/node_modules/axe-core
check_file_target "$AGENT_DEST"
check_file_target "$AXE_DEST"

if ((!RUNTIME_ONLY || LINK)); then
    check_dir_components "$PREFIX" bin
    check_file_target "$CLI_DEST"
fi
if ((CREATE_BIN_LINK)); then
    preflight_symlink "$CLI_DEST" "$BIN_LINK"
fi

if [[ -n "$BINARY_PATH" ]]; then
    [[ -f "$BINARY_PATH" && -r "$BINARY_PATH" && -s "$BINARY_PATH" ]] ||
        die "binário da CLI inválido ou vazio: $BINARY_PATH"
fi

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/japu-install.XXXXXX")" || die "não foi possível criar diretório temporário"
cleanup() {
    if [[ -n "${TMP_DIR:-}" && -d "$TMP_DIR" ]]; then
        rm -rf -- "$TMP_DIR"
    fi
}
trap cleanup EXIT

info "baixando runtime para $PLATFORM_LABEL $ARCH"
download_file "$AGENT_TGZ_URL" "$TMP_DIR/agent-browser.tgz"
verify_sha256 "$TMP_DIR/agent-browser.tgz" "$AGENT_TGZ_SHA256"
download_file "$AXE_TGZ_URL" "$TMP_DIR/axe-core.tgz"
verify_sha256 "$TMP_DIR/axe-core.tgz" "$AXE_TGZ_SHA256"

mkdir -p -- "$TMP_DIR/agent-browser" "$TMP_DIR/axe-core"
tar -xzf "$TMP_DIR/agent-browser.tgz" -C "$TMP_DIR/agent-browser" \
    --no-same-owner --no-same-permissions package/bin/agent-browser package/package.json
tar -xzf "$TMP_DIR/axe-core.tgz" -C "$TMP_DIR/axe-core" \
    --no-same-owner --no-same-permissions package/axe.min.js package/package.json

AGENT_STAGE="$TMP_DIR/agent-browser/package/bin/agent-browser"
AXE_STAGE="$TMP_DIR/axe-core/package/axe.min.js"
[[ -f "$AGENT_STAGE" && ! -L "$AGENT_STAGE" ]] || die "binário do agent-browser inválido no pacote"
[[ -f "$AXE_STAGE" && ! -L "$AXE_STAGE" ]] || die "axe.min.js inválido no pacote"
verify_sha256 "$AGENT_STAGE" "$AGENT_BIN_SHA256"
verify_sha256 "$AXE_STAGE" "$AXE_MIN_SHA256"
grep -Fq "\"version\": \"$AGENT_BROWSER_VERSION\"" "$TMP_DIR/agent-browser/package/package.json" ||
    die "versão inesperada do pacote agent-browser"
grep -Fq "\"version\": \"$AXE_CORE_VERSION\"" "$TMP_DIR/axe-core/package/package.json" ||
    die "versão inesperada do pacote axe-core"

CLI_SRC=""
if ((!RUNTIME_ONLY)); then
    if [[ -n "$BINARY_PATH" ]]; then
        CLI_SRC="$BINARY_PATH"
        if [[ -n "$BINARY_SHA256" ]]; then
            verify_sha256 "$CLI_SRC" "$BINARY_SHA256"
        fi
    elif [[ -n "$SOURCE_DIR" ]]; then
        info "compilando CLI com cargo install --locked --path"
        CARGO_TARGET_DIR="$TMP_DIR/cargo-target" \
            cargo install --locked --path "$SOURCE_DIR" --root "$TMP_DIR/cargo-root" >&2
        CLI_SRC="$TMP_DIR/cargo-root/bin/japu"
        [[ -f "$CLI_SRC" && ! -L "$CLI_SRC" && -x "$CLI_SRC" ]] ||
            die "cargo install não produziu bin/japu"
    else
        RELEASE_URL="${RELEASE_BASE_URL}/${RELEASE_VERSION}/japu-${PLATFORM}-${RELEASE_ARCH}"
        CLI_SRC="$TMP_DIR/japu-${PLATFORM}-${RELEASE_ARCH}"
        download_file "$RELEASE_URL" "$CLI_SRC"
        EXPECTED_BIN_SHA="$BINARY_SHA256"
        if [[ -z "$EXPECTED_BIN_SHA" ]]; then
            CHECKSUM_URL="${RELEASE_URL}.sha256"
            if curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
                --connect-timeout 15 --max-time 60 -o "$TMP_DIR/cli.sha256" "$CHECKSUM_URL"; then
                EXPECTED_BIN_SHA="$(awk 'NR == 1 { print $1 }' "$TMP_DIR/cli.sha256")"
            else
                die "checksum ausente em $CHECKSUM_URL; informe --binary-sha256"
            fi
        fi
        EXPECTED_BIN_SHA="$(validate_sha256 "$EXPECTED_BIN_SHA")"
        verify_sha256 "$CLI_SRC" "$EXPECTED_BIN_SHA"
    fi
fi

# Instalação dos arquivos (somente depois de toda a validação).
safe_mkdirs "$PREFIX" \
    runtime \
    runtime/node_modules \
    runtime/node_modules/@agent-browser \
    "runtime/node_modules/@agent-browser/$AGENT_PKG_NAME" \
    "runtime/node_modules/@agent-browser/$AGENT_PKG_NAME/bin" \
    runtime/node_modules/axe-core
install_file "$AGENT_STAGE" "$AGENT_DEST" 0755
install_file "$AXE_STAGE" "$AXE_DEST" 0644
verify_sha256 "$AGENT_DEST" "$AGENT_BIN_SHA256"
verify_sha256 "$AXE_DEST" "$AXE_MIN_SHA256"

if ((!RUNTIME_ONLY)); then
    safe_mkdirs "$PREFIX" bin
    install_file "$CLI_SRC" "$CLI_DEST" 0755
fi

if ((CREATE_BIN_LINK)); then
    safe_symlink "$CLI_DEST" "$BIN_LINK"
fi

printf 'runtime agent-browser: %s\n' "$AGENT_DEST"
printf 'runtime axe-core: %s\n' "$AXE_DEST"
if ((!RUNTIME_ONLY)); then
    printf 'cli: %s\n' "$CLI_DEST"
fi
if ((CREATE_BIN_LINK)); then
    printf 'link: %s -> %s\n' "$BIN_LINK" "$CLI_DEST"
fi
