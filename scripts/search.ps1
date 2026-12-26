# Keeps running next to the hub. Answers two kinds of request, one JSON line in, one JSON line out:
#   {"id":1,"cmd":"find","q":"duskscape"}                               files and folders from Windows' own search index
#   {"id":2,"cmd":"icon","path":"C:\\x.exe","out":"C:\\y.png","size":64,"preview":false}   save its icon (or a preview)
# Staying open is what makes this fast: starting PowerShell fresh for every keystroke would take about a second each.
[Console]::InputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8
. "$PSScriptRoot\icon-lib.ps1"
$conn = $null
function Find([string]$q) {
  if (-not $script:conn) {
    $script:conn = New-Object -ComObject ADODB.Connection
    $script:conn.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';")   # the same index the Start menu searches
  }
  $safe = ($q -replace '[^\p{L}\p{N} .-]', ' ').Trim()     # letters, digits, space, dot, dash only: nothing else reaches the query
  if (-not $safe) { return @() }
  $sql = "SELECT TOP 14 System.ItemNameDisplay, System.ItemPathDisplay, System.ItemTypeText, System.Kind, System.Link.TargetParsingPath, System.Link.TargetUrl FROM SYSTEMINDEX " +
         "WHERE SCOPE='file:' AND (CONTAINS(System.FileName, '`"$safe*`"') OR System.FileName LIKE '$safe%') ORDER BY System.Search.Rank DESC"
  $rs = $script:rs = $script:conn.Execute($sql); $found = @()   # also kept script-wide so the catch below can close it
  while (-not $rs.EOF) {
    $found += @{ name = "$($rs.Fields.Item(0).Value)"; path = "$($rs.Fields.Item(1).Value)"; type = "$($rs.Fields.Item(2).Value)"
                 folder = (@($rs.Fields.Item(3).Value) -contains 'folder'); link = "$($rs.Fields.Item(4).Value)$($rs.Fields.Item(5).Value)" }
    $rs.MoveNext()
  }
  $rs.Close(); $found
}
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $reply = @{}
  try {
    $m = $line | ConvertFrom-Json; $reply.id = $m.id
    if ($m.cmd -eq 'find') { $reply.files = @(Find $m.q) }
    elseif ($m.cmd -eq 'icon') { [HubIcon]::Save($m.path, $m.out, [int]$m.size, [bool]$m.preview); $reply.ok = $true }
  } catch { try { if ($script:rs) { $script:rs.Close() } } catch {}; $script:rs = $null; try { if ($script:conn) { $script:conn.Close() } } catch {}; $script:conn = $null; $reply.error = "$($_.Exception.Message)" }
  [Console]::Out.WriteLine((ConvertTo-Json $reply -Compress -Depth 4))
}
