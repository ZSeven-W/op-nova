// Fixed input for both engines. The frame number comes from the test driver.
const colors = ["#61e5d1","#a798ff","#ffae61","#fafafc"];
function frame(dt,i,g) {
    const t=i.mx;
    g.rect(0,0,1280,720,"#101323");
    for (let band=0;band<4;band++) {
        for (let j=0;j<256;j++) {
            const id=band*256+j;
            const x=(id*137+t*(1+band))%1264;
            const y=(id*79+t*(1+(j%5)))%704;
            g.rect(x,y,6+band*2,6+band*2,colors[band]);
        }
    }
}
