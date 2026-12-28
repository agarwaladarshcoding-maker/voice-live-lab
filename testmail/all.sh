#!/bin/zsh
# One job after another: they share the free token limit and the one screen. Needs S (scratch folder with the helpers) and GEMINI_API_KEY.
cd "$(dirname $0)"; r() { echo "=== $1: $4"; python3 drive.py "$@"; sleep 14; }
for i in 1 2 3 4 5; do r both$i 0 Verma "Delete both mails from Rahul"; r voice_two$i 0 Verma ../audio/mail_delete_open.pcm; done
for i in 1 2; do r voice_send$i 0 Verma ../audio/mail_reply_send.pcm; r ask$i 0 Verma "Open Rahul's mail"; done
r reply 0 Verma "Reply to Priya that I will come at five"
r send 0 Verma "Reply to Priya that I will come at five and send it"
r no 0 no "Delete the weekly digest"
r slow 4000 Verma "Open Karan's mail and reply that I like the second photo"
