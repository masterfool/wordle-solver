# Serves the web/ directory on http://localhost:8000 for local development.
# Any static file server works; this one exists because it needs nothing
# beyond Windows PowerShell.
param([int]$Port = 8000)

$root = Join-Path $PSScriptRoot '..\web' | Resolve-Path

$mimeTypes = @{
    '.html' = 'text/html; charset=utf-8'
    '.js'   = 'text/javascript; charset=utf-8'
    '.css'  = 'text/css; charset=utf-8'
    '.wasm' = 'application/wasm'
    '.json' = 'application/json'
    '.ts'   = 'text/plain'
    '.txt'  = 'text/plain'
}

$listener = [System.Net.HttpListener]::new()
$listener.Prefixes.Add("http://localhost:$Port/")
$listener.Start()
Write-Host "Serving $root at http://localhost:$Port/ (Ctrl+C to stop)"

try {
    while ($listener.IsListening) {
        $context = $listener.GetContext()
        # A client hanging up mid-response must not take the server down.
        try {
            $request = $context.Request
            $response = $context.Response

            $relative = $request.Url.AbsolutePath.TrimStart('/')
            if ($relative -eq '') { $relative = 'index.html' }
            $path = Join-Path $root $relative

            if ((Test-Path $path -PathType Leaf) -and
                ([System.IO.Path]::GetFullPath($path)).StartsWith($root.Path)) {
                $bytes = [System.IO.File]::ReadAllBytes($path)
                $ext = [System.IO.Path]::GetExtension($path).ToLower()
                if ($mimeTypes.ContainsKey($ext)) {
                    $response.ContentType = $mimeTypes[$ext]
                }
                $response.ContentLength64 = $bytes.Length
                $response.OutputStream.Write($bytes, 0, $bytes.Length)
            } else {
                $response.StatusCode = 404
            }
            $response.Close()
        } catch {
            try { $context.Response.Abort() } catch {}
        }
    }
} finally {
    $listener.Stop()
}
