# Reads lines with the parser of PowerShell, and prints the program and its arguments, or null. Nothing is run.
$reader = [IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.UTF8Encoding]::new($false))
foreach ($line in $reader.ReadToEnd().Split([char]0)) {
    $problems = $null
    $tree = [Management.Automation.Language.Parser]::ParseInput($line, [ref]$null, [ref]$problems)
    # Other statements, such as an assignment, have no elements.
    $commands = @($tree.EndBlock.Statements | ForEach-Object { $_.PipelineElements ?? 'another statement' })
    if ($problems.Count -or $commands.Count -ne 1 -or -not $commands[0].CommandElements) {
        'null'
        continue
    }
    $elements = @($commands[0].CommandElements)
    $words = @(foreach ($element in $elements) {
        # An option such as -p is not a text for the parser, but the program gets it as it is written.
        if ($element.GetType().Name -eq 'CommandParameterAst') { $element.Extent.Text } else { $element.Value }
    })
    if ($words.Count -eq $elements.Count -and $words -notcontains $null) {
        ConvertTo-Json -Compress -InputObject @($words | ForEach-Object { "$_" })
    } else {
        'null'
    }
}
