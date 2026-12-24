import { writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { json, sha } from './check.mjs'

const root = process.argv[2]
const report = json(root + '/report.json')
assert.deepEqual(report, json('docs/art/round36/report.json'))
assert.equal(sha(root + '/overview.png'), sha('docs/art/round36/overview.png'))
for (const [file, hash] of Object.entries(report.frames))
  assert.equal(sha(root + '/proofs/' + file), hash, file)
const options = Object.keys(report.report)
  .map((id) => '<option>' + id + '</option>')
  .join('')
writeFileSync(
  root + '/index.html',
  `<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><title>IF Engine · 第 36 轮合成稿</title>
<style>
body{background:#101820;color:#ffedc9;text-align:center;font:16px system-ui}
select,button{background:#192838;color:inherit;border:1px solid #937445;padding:8px;margin:5px}
img{display:block;margin:10px auto;max-width:100%;max-height:85vh;cursor:zoom-in}
img.full{max-width:none;max-height:none;cursor:zoom-out}
</style>
<header>IF Engine　·　通用美术复核
<button id="prev">上一张</button><select id="screenId" aria-label="画面">${options}</select><button id="next">下一张</button>
<select id="lang" aria-label="语言"><option>zh-CN</option><option>en-GB</option></select>
<select id="size" aria-label="高度"><option>720</option><option>1080</option><option>1440</option></select>
</header><img id="proof" alt="合成稿"><small>点击画面查看原始像素　·　方向键切换场景</small>
<script>
const [page,locale,height]=document.querySelectorAll('select')
const img=document.querySelector('img')
function show(){img.src='proofs/'+[page.value,locale.value,height.value].join('-')+'.png'}
function go(n){page.selectedIndex=(page.selectedIndex+n+page.length)%page.length;show()}
document.querySelector('#prev').onclick=()=>go(-1)
document.querySelector('#next').onclick=()=>go(1)
document.onchange=show
document.onkeydown=e=>{if(e.target.tagName!=='SELECT' && ['ArrowLeft','ArrowRight'].includes(e.key))go(e.key==='ArrowLeft'?-1:1)}
img.onclick=()=>img.classList.toggle('full')
show()
</script></html>`,
)
