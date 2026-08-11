# Regenerates words.txt, the list of possible Wordle solutions the solver
# searches over.
#
# Sources:
#   - wordletools.azurewebsites.net tracks the NYT WordleBot's current word
#     list along with WordleBot's estimate of how likely each word is to be
#     a solution (capped at 58%).
#   - rockpapershotgun.com maintains the list of all past Wordle answers,
#     used here only to sanity-check coverage.
#
# Rule: keep words WordleBot weights at >= 36% — the weights are sharply
# bimodal, with a large cluster above 36% and mostly junk below — then apply
# the manual allow/deny lists. As of June 2026 this covers every historical
# answer except moult and humph (pre-NYT-era picks, deliberately excluded)
# and any denied words.
$ErrorActionPreference = 'Stop'

$weightFloor = 36.0

# Gap words (1-36% weight) judged plausible enough to keep anyway.
$allow = @('debar', 'dowse', 'defog', 'achoo', 'lemma', 'caret', 'octal',
           'ovate', 'pshaw')

# Editorial prune: words the NYT is judged unlikely to ever pick as an
# answer (in the spirit of their own removals of slave/wench/lynch), even
# though WordleBot still lists them. booby was once a real answer; pruning
# it is a deliberate bet that it won't repeat.
$denyEditorial = @('hussy', 'bigot', 'harem', 'butch', 'nappy', 'moron',
                   'idiot', 'fatty', 'feces', 'fecal', 'urine', 'vomit',
                   'booby')

# Implausibility prune: words that clear the weight floor but read as too
# obscure, too dialectal, or too much of a bare -er/-y derivation to be a
# likely answer. Judged one at a time as they turn up in play.
$denyImplausible = @('capon', 'carer', 'carob', 'gimme', 'glace', 'gonna',
                     'gorse', 'gotta', 'hammy', 'hider', 'hinky', 'jammy',
                     'kinda', 'kissy', 'luger', 'missy', 'parer')

# Applied last, so denials win over the weight rule and the allow list.
$deny = $denyEditorial + $denyImplausible

Write-Host 'Fetching WordleBot weights from wordletools.azurewebsites.net...'
$weightsPage = (Invoke-WebRequest 'https://wordletools.azurewebsites.net/weightedbottles?SortOrder=ByWeight&submit=Submit' -UseBasicParsing).Content
$weights = @{}
foreach ($m in [regex]::Matches($weightsPage, '<td>([A-Z]{5})</td>\s*<td>\s*([\d.]+)%')) {
    $weights[$m.Groups[1].Value.ToLower()] = [double]$m.Groups[2].Value
}
if ($weights.Keys.Count -lt 3000) {
    throw "Only parsed $($weights.Keys.Count) weighted words; page layout may have changed."
}
Write-Host "  $($weights.Keys.Count) weighted words"

Write-Host 'Fetching historical answers from rockpapershotgun.com...'
$answersPage = (Invoke-WebRequest 'https://www.rockpapershotgun.com/wordle-past-answers' -UseBasicParsing).Content
$historical = [regex]::Matches($answersPage, '<li>([A-Z]{5})</li>') |
    ForEach-Object { $_.Groups[1].Value.ToLower() } | Sort-Object -Unique
if ($historical.Count -lt 1500) {
    throw "Only parsed $($historical.Count) historical answers; page layout may have changed."
}
Write-Host "  $($historical.Count) unique historical answers"

$words = $weights.Keys | Where-Object { $weights[$_] -ge $weightFloor }
$words = @($words) + @($allow | Where-Object { $_ -notin $words })
$words = $words | Where-Object { $_ -notin $deny } | Sort-Object

$malformed = $words | Where-Object { $_ -notmatch '^[a-z]{5}$' }
if ($malformed) { throw "Malformed words: $($malformed -join ' ')" }

$missingHistorical = $historical | Where-Object { $_ -notin $words }
Write-Host "Historical answers excluded (expect moult, humph, and denied words):"
Write-Host "  $($missingHistorical -join ' ')"

$out = Join-Path (Resolve-Path "$PSScriptRoot\..") 'words.txt'
[System.IO.File]::WriteAllText($out, (($words -join "`n") + "`n"))
Write-Host "Wrote $($words.Count) words to words.txt"
