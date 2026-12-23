C=/c/Users/paril/AppData/Local/Temp/claude/s/306962437979/scratchpad
for g in $1; do bash $C/shot.sh $g; done > $C/all$2.txt
echo done >> $C/all$2.txt
