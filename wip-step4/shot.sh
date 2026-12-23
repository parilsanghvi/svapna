cd /e/svapna-scratch/ui-tests
node scripts/tests/ui-shots.mjs --playwright E:/svapna-work/tools/playwright-core-1.65.2/node_modules/playwright-core --url http://localhost:${2:-5191} --out C:/Users/paril/AppData/Local/Temp/claude/s/306962437979/scratchpad/shots --only=$1 2>&1 | cut -c1-900 | sed 's#C:.*/shots/##'
