// Offline gameplay and geometry shared by the browser and WeChat Mini Program.
(function () {
  "use strict";
  function game(project) {
    const rules = project.rules, refs = project.refs;
    let state;
    function reset() {
      state = { turn: 1, wave: 0, hp: rules ? rules.hp : 0, enemy: rules ? rules.waves[0].hp : 0,
        energy: 2, beat: 0, index: 0, report: "" };
      return view();
    }
    function outcome() {
      if (!rules) return 0;
      if (state.enemy === 0 && state.wave === rules.waves.length - 1) return 1;
      return state.hp === 0 || state.turn > rules.turns ? -1 : 0;
    }
    function threat() {
      const wave = rules.waves[state.wave];
      return outcome() ? 0 : wave.pattern[state.beat] + (2 * state.enemy <= wave.hp ? wave.rage : 0);
    }
    function view() {
      const s = state;
      if (!rules) {
        const file = refs[s.index];
        return { battle: false, name: project.files[file].name, file, url: project.files[file].url || "",
          page: s.index + 1, count: refs.length };
      }
      const wave = rules.waves[s.wave], result = outcome();
      return {
        battle: true, hero: rules.hero, enemyName: wave.name, hp: s.hp, maxHp: rules.hp,
        enemy: s.enemy, maxEnemy: wave.hp, energy: s.energy, wave: s.wave + 1, count: rules.waves.length,
        turn: Math.min(s.turn, rules.turns), turns: rules.turns, threat: threat(), outcome: result, report: s.report,
        hpBar: Math.round(100 * s.hp / rules.hp), enemyBar: Math.round(100 * s.enemy / wave.hp),
        sky: refs[0], units: [refs[1],refs[s.wave + 2]],
        cards: rules.skills.map((a,i) => ({
          id: i, name: a.name, energy: (a.energy > 0 ? "+" : "") + a.energy,
          locked: result !== 0 || s.energy + a.energy < 0,
          compact: [["伤",a.damage],["防",a.guard],["疗",a.heal]].filter(v=>v[1]).map(v=>v.join("")).join(" ")||"充能",
          stats: [["伤害",a.damage],["格挡",a.guard],["回复",a.heal]]
            .filter(v => v[1]).map(v => v.join(" ")).join("  ·  ") || "充能"
        }))
      };
    }
    function play(id) {
      if (!Number.isInteger(id)) return view();
      const s = state;
      if (!rules) { s.index = (s.index + (id > 0 ? 1 : -1) + refs.length) % refs.length; return view(); }
      const skill = rules.skills[id];
      if (!skill || outcome() || s.energy + skill.energy < 0) return view();
      const incoming = threat(), damage = Math.min(s.enemy,skill.damage);
      s.energy = Math.min(5,s.energy + skill.energy);
      s.hp = Math.min(rules.hp, s.hp + skill.heal);
      s.enemy -= damage;
      if (!s.enemy) {
        s.report = "击破 " + rules.waves[s.wave].name;
        if (s.wave + 1 === rules.waves.length) return view();
        s.wave++; s.beat = 0; s.enemy = rules.waves[s.wave].hp;
      } else {
        const loss = Math.max(0,incoming - skill.guard);
        s.hp = Math.max(0,s.hp - loss);
        s.beat = (s.beat + 1) % rules.waves[s.wave].pattern.length;
        s.report = skill.name + "   ·   伤害 " + damage + "   /   承伤 " + loss;
      }
      if (s.hp) s.turn++;
      return view();
    }
    reset();
    return { play, view, reset };
  }

  // All parts of an actor reuse vertex/index buffers for identical local geometry.
  function renderer(canvas, project, decode) {
    const gl=canvas.getContext("webgl",{alpha:true,antialias:true,preserveDrawingBuffer:true});
    if(!gl) throw new Error("此设备无法启动 WebGL");
    const program=gl.createProgram();
    function shader(type,source) {
      const sh=gl.createShader(type);
      gl.shaderSource(sh,source);gl.compileShader(sh);
      if(!gl.getShaderParameter(sh,gl.COMPILE_STATUS))throw new Error(gl.getShaderInfoLog(sh));
      gl.attachShader(program,sh);gl.deleteShader(sh);
    }
    shader(gl.VERTEX_SHADER,[
      "attribute vec3 position,normal,tint; uniform mat4 M,N; uniform vec3 center,base;",
      "uniform float radius; uniform vec2 fit;uniform mat3 rot; varying vec3 col,norm;",
      "void main(){vec3 p=rot*((M*vec4(position,1.)).xyz-center)/radius;",
      "gl_Position=vec4(p.xy*fit,-p.z*.28,1.-p.z*.10);",
      "norm=rot*(N*vec4(normal,0.)).xyz;col=tint*base;}"
    ].join("\n"));
    shader(gl.FRAGMENT_SHADER,[
      "precision mediump float;varying vec3 col,norm;",
      "void main(){vec3 n=normalize(norm);vec3 key=normalize(vec3(-.55,.85,.65));",
      "float l=max(dot(n,key),0.);float h=pow(max(0.,dot(n,normalize(key+vec3(0.,0.,1.)))),34.);",
      "float rim=pow(max(0.,1.-abs(n.z)),3.);",
      "gl_FragColor=vec4(col*(.58+.48*l)+.24*h+rim*vec3(.13,.17,.22),1.);}"
    ].join("\n"));
    gl.linkProgram(program);
    if(!gl.getProgramParameter(program,gl.LINK_STATUS))throw new Error(gl.getProgramInfoLog(program));
    gl.useProgram(program);gl.enable(gl.DEPTH_TEST);gl.depthFunc(gl.LEQUAL);gl.clearColor(0,0,0,0);
    const loc={};
    for(const key of ["M","N","base","rot","fit","center","radius"])loc[key]=gl.getUniformLocation(program,key);
    for(const key of ["position","normal","tint"]){
      loc[key]=gl.getAttribLocation(program,key);gl.enableVertexAttribArray(loc[key]);
    }
    const shapes={};
    function buffers(id) {
      if(!shapes[id]){
        const data=decode(project.shapes[id]);
        const n=new DataView(data).getUint32(0,true), size=n>65535?4:2;
        if(size===4 && !gl.getExtension("OES_element_index_uint"))throw new Error("此设备需要较小的网格");
        function buffer(kind,start,length) {
          const b=gl.createBuffer();gl.bindBuffer(kind,b);
          gl.bufferData(kind,new Uint8Array(data,start,length),gl.STATIC_DRAW);return b;
        }
        shapes[id]={v:buffer(gl.ARRAY_BUFFER,4,n*20),i:buffer(gl.ELEMENT_ARRAY_BUFFER,4+n*20,data.byteLength-4-n*20),
          type:size===2?gl.UNSIGNED_SHORT:gl.UNSIGNED_INT,count:(data.byteLength-4-n*20)/size};
      }
      return shapes[id];
    }
    function draw(file,angle) {
      gl.viewport(0,0,canvas.width,canvas.height);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
      if(file==null)return;
      const mesh=project.files[file].mesh,ratio=canvas.width/canvas.height;
      const a=Math.cos(angle),b=Math.sin(angle),u=Math.cos(.18),v=Math.sin(.18);
      gl.uniformMatrix3fv(loc.rot,false,[a,b*v,-b*u, 0,u,v, b,-a*v,a*u]);
      gl.uniform2f(loc.fit,.86/Math.max(1,ratio),.86*Math.min(1,ratio));
      gl.uniform3fv(loc.center,mesh.center);gl.uniform1f(loc.radius,mesh.radius);
      for(const piece of mesh.parts){
        const shape=buffers(piece[0]);
        gl.bindBuffer(gl.ARRAY_BUFFER,shape.v);gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,shape.i);
        gl.vertexAttribPointer(loc.position,3,gl.FLOAT,false,20,0);
        gl.vertexAttribPointer(loc.normal,3,gl.BYTE,true,20,12);
        gl.vertexAttribPointer(loc.tint,3,gl.UNSIGNED_BYTE,true,20,15);
        gl.uniformMatrix4fv(loc.M,false,piece[1]);gl.uniformMatrix4fv(loc.N,false,piece[2]);
        gl.uniform3fv(loc.base,piece[3]);gl.drawElements(gl.TRIANGLES,shape.count,shape.type,0);
      }
      if(gl.getError()!==gl.NO_ERROR)throw new Error("WebGL 绘制失败");
    }
    function dispose(){
      Object.keys(shapes).forEach(id=>{gl.deleteBuffer(shapes[id].v);gl.deleteBuffer(shapes[id].i);});
      gl.deleteProgram(program);
    }
    return {draw,dispose};
  }
  const runtime={game,renderer};
  if(typeof module!=="undefined" && module.exports)module.exports=runtime;
  else window.ForgeRuntime=runtime;
})();
