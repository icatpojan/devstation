<?php
// Uji SMTP DevStation via PHP socket (jalankan: php test/test-smtp.php)
$host = '127.0.0.1';
$port = 2525;
$from = 'php-app@devstation.test';
$to   = 'developer@example.test';
$subject = 'PHP SMTP Test - ' . date('H:i:s');

$sock = fsockopen($host, $port, $errno, $errstr, 5);
if (!$sock) {
    fwrite(STDERR, "Gagal terhubung ke $host:$port ($errstr)\n");
    exit(1);
}

$read = fn() => fgets($sock, 1024);
$send = function (string $cmd) use ($sock, $read) {
    fwrite($sock, $cmd . "\r\n");
    return $read();
};

echo $read();
echo $send("HELO localhost");
echo $send("MAIL FROM:<$from>");
echo $send("RCPT TO:<$to>");
echo $send("DATA");

$msg = implode("\r\n", [
    "From: PHP App <$from>",
    "To: <$to>",
    "Subject: $subject",
    "MIME-Version: 1.0",
    "Content-Type: text/html; charset=utf-8",
    "",
    "<h2>PHP SMTP Test Berhasil!</h2><p>Dikirim dari <code>test/test-smtp.php</code> ke <code>$host:$port</code>.</p>",
    ".",
]);

echo $send($msg);
echo $send("QUIT");
fclose($sock);
echo "Selesai! Cek tab Mail Catcher di DevStation.\n";
