// Compare the packed 32-bit downsampler with a scalar 2x2 reference.
const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const code = fs.readFileSync('extension/desktop.js', 'utf8');
const half = vm.runInNewContext('('+code.slice(code.indexOf('function half('),code.indexOf(' let scratch')).trim()+')');
for(const nv of [false,true]){
  for(const [w,h] of [[8,4],[40,36],[1920,1080]]){
    const n=w*h;
    const src=new Uint8Array(8+n*1.5);
    src[4]=+nv;
    for(let i=8;i<src.length;i++)src[i]=(i*39+(i>>3)*17)%256;
    const out=half(src,w,h,nv);
    let k=8;
    function check(offset,width,height,channels){
      const stride=width*channels;
      for(let y=0;y<height;y+=2){
        for(let x=0;x<width;x+=2){
          for(let c=0;c<channels;c++){
            const j=offset+y*stride+x*channels+c;
            const expected=Math.round((src[j]+src[j+channels]+src[j+stride]+src[j+stride+channels])/4);
            assert.equal(out[k++],expected);
          }
        }
      }
    }
    check(8,w,h,1);
    check(8+n,w/2,h/2,nv?2:1);
    if(!nv)check(8+n*1.25,w/2,h/2,1);
    assert.equal(k,out.length);
    assert.equal(out[0]+out[1]*256,w/2);
    assert.equal(out[2]+out[3]*256,h/2);
  }
}
