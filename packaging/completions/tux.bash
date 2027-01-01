_tux() {
    local cur="${COMP_WORDS[COMP_CWORD]}" choices
    local program=tux
    case ${COMP_WORDS[0]##*/} in
        tuxdeck) program=tuxdeck ;;
        tuxdeck-cli) program=tuxdeck-cli ;;
    esac
    choices=$(command "$program" __complete "${COMP_WORDS[@]:1:COMP_CWORD-1}") || return
    if [[ $choices == @files ]]; then
        compopt -o default
        COMPREPLY=()
    else
        mapfile -t COMPREPLY < <(compgen -W "$choices" -- "$cur")
    fi
}
complete -F _tux tux tuxdeck-cli tuxdeck
