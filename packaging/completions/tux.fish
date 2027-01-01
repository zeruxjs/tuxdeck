function __tux_options
    set -l words (commandline -opc)
    switch (basename -- "$words[1]")
        case tuxdeck
            command tuxdeck __complete $words[2..-1]
        case tuxdeck-cli
            command tuxdeck-cli __complete $words[2..-1]
        case '*'
            command tux __complete $words[2..-1]
    end
end
for program in tux tuxdeck tuxdeck-cli
    complete -c $program -f -n 'not contains -- @files (__tux_options)' -a '(__tux_options)'
    complete -c $program -F -n 'contains -- @files (__tux_options)'
end
