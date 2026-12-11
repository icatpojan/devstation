param(
    [string]$HostName = "127.0.0.1",
    [int]$Port = 2525,
    [string]$From = "dev@devstation.test",
    [string]$To = "user@example.test",
    [string]$Subject = "DevStation SMTP Test ($(Get-Date -Format 'HH:mm:ss'))"
)

$client = New-Object System.Net.Sockets.TcpClient($HostName, $Port)
$stream = $client.GetStream()
$reader = New-Object System.IO.StreamReader($stream)
$writer = New-Object System.IO.StreamWriter($stream)
$writer.AutoFlush = $true

function Read-Smtp {
    $line = $reader.ReadLine()
    Write-Host "< $line"
    return $line
}

function Send-Smtp([string]$cmd) {
    Write-Host "> $cmd"
    $writer.WriteLine($cmd)
    return Read-Smtp
}

try {
    Read-Smtp | Out-Null
    Send-Smtp "HELO localhost" | Out-Null
    Send-Smtp "MAIL FROM:<$From>" | Out-Null
    Send-Smtp "RCPT TO:<$To>" | Out-Null
    Send-Smtp "DATA" | Out-Null

    $boundary = "----=_Part_$(Get-Random)"
    $body = @"
From: DevStation Test <$From>
To: <$To>
Subject: $Subject
MIME-Version: 1.0
Content-Type: multipart/alternative; boundary="$boundary"

--$boundary
Content-Type: text/plain; charset=utf-8

Halo! Ini adalah email uji coba dari script test/test-smtp.ps1 ke DevStation Mail Catcher.
Waktu: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')

--$boundary
Content-Type: text/html; charset=utf-8

<html>
  <body style="font-family: sans-serif; padding: 20px; color: #1e293b;">
    <h2 style="color: #f97316;">DevStation SMTP Test Berhasil!</h2>
    <p>Email ini dikirim melalui <code>$HostName`:$Port</code> menggunakan script <code>test/test-smtp.ps1</code>.</p>
    <p style="color: #64748b; font-size: 12px;">Waktu: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')</p>
  </body>
</html>
--$boundary--
.
"@
    $writer.Write(($body -replace "`r?`n", "`r`n") + "`r`n")
    Read-Smtp | Out-Null
    Send-Smtp "QUIT" | Out-Null
    Write-Host "`nSukses! Cek tab Mail Catcher di DevStation." -ForegroundColor Green
}
finally {
    $client.Close()
}
