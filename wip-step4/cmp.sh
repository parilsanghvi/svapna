cd /e/svapna-scratch/ui-tests
node scripts/tests/ui-compare.mjs --playwright E:/svapna-work/tools/playwright-core-1.65.2/node_modules/playwright-core --base http://localhost:5192 --tip http://localhost:5191 --from bc75b49 --only $1 2>&1 | cut -c1-600
