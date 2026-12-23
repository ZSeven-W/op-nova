// A row holds enemy HP, energy, wave, turn, threat, outcome and three transitions.
// Player HP remains path-dependent and is tracked independently.
private struct Encounter:Decodable{
    struct Rules:Decodable {
        struct Wave:Decodable{var name:String;var hp:Int}
        struct Skill:Decodable{var name:String;var damage,guardValue,heal,energy:Int
            enum CodingKeys:String,CodingKey {case name,damage,heal,energy;case guardValue="guard"}
        }
        var hero,title:String
        var turns,hp:Int
        var skills:[Skill];var waves:[Wave]
    }
    let rules:Rules
    let rows:[[Int]]
    let actors:[String]
}
private func loadBattle()->Encounter?{
    let url=resources.appendingPathComponent("battle.json")
    guard FileManager.default.fileExists(atPath:url.path) else{return nil}
    return try! JSONDecoder().decode(Encounter.self,from:Data(contentsOf:url))
}
private struct BattleView:View{
    let game:Encounter
    @State private var index=0
    @State private var health:Int
    @State private var scene:SCNScene
    @State private var info="选择技能，击破所有敌人"
    init(game:Encounter){
        self.game=game
        _health=State(initialValue:game.rules.hp)
        _scene=State(initialValue:Self.makeScene(game,0))
    }
    var row:[Int]{game.rows[index]}
    var outcome:Int{health<=0 ? -1 : row[6]}
    static func makeScene(_ game:Encounter,_ wave:Int)->SCNScene{
        let scene=SCNScene()
        scene.background.contents=Picture(contentsOfFile:resources.appendingPathComponent("arena.png").path)
        for i in 0...1{
            let file=game.actors[i==0 ? 0 : wave+1]
            let url=resources.appendingPathComponent(file)
            let ship=SCNNode()
            if file.hasSuffix(".mesh"){
                ship.geometry=try? loadMesh(url)
                ship.eulerAngles=SCNVector3(0.18,i==0 ? 0.79 : -0.79,0)
            }else if let image=Picture(contentsOfFile:url.path){
                let scale=2.05/max(image.size.width,image.size.height)
                let plane=SCNPlane(width:image.size.width*scale,height:image.size.height*scale)
                let mat=SCNMaterial();mat.diffuse.contents=image;mat.lightingModel = .constant
                plane.materials=[mat];ship.geometry=plane
            }
            ship.name=i==0 ? "hero":"enemy"
            ship.position=SCNVector3(i==0 ? -1.35:1.35,0,0)
            scene.rootNode.addChildNode(ship)
        }
        let camera=SCNNode();camera.camera=SCNCamera();camera.camera?.usesOrthographicProjection=true
        camera.camera?.projectionDirection = .horizontal
        camera.camera?.orthographicScale=5.5;camera.position=SCNVector3(0,0,8)
        scene.rootNode.addChildNode(camera)
        for kind in [SCNLight.LightType.ambient,.directional]{
            let light=SCNNode();light.light=SCNLight();light.light?.type=kind
            light.light?.intensity=kind == .ambient ? 435:790;light.eulerAngles=SCNVector3(-0.55,-0.22,0)
            scene.rootNode.addChildNode(light)
        }
        return scene
    }
    func play(_ skill:Int){
        let old=row, next=old[7+skill]
        guard next>=0 && outcome==0 else{return}
        let action=game.rules.skills[skill]
        let new=game.rows[next]
        let loss=(new[3] != old[3] || new[1]==0) ? 0 : max(0,old[5]-action.guardValue)
        health=min(game.rules.hp,health+action.heal)-loss
        index=next
        info="\(action.name)   ·   伤害 \(min(old[1],action.damage))    承伤 \(loss)"
        if old[3] != new[3]{scene=Self.makeScene(game,new[3])}
        else if let ship=scene.rootNode.childNode(withName:"hero",recursively:true){
            let dash=SCNAction.moveBy(x:0.26,y:0,z:0,duration:0.11)
            ship.runAction(.sequence([dash,dash.reversed()]))
        }
    }
    func bar(_ name:String,_ hp:Int,_ total:Int,_ tint:Color)->some View{
        VStack(alignment:.leading,spacing:6){
            Text(name).bold().lineLimit(1)
            ProgressView(value:Double(max(0,hp)),total:Double(total)).tint(tint)
            Text("\(max(0,hp)) / \(total)").foregroundStyle(tint).font(.caption.monospacedDigit())
        }.frame(maxWidth:.infinity)
    }
    var body:some View{
        let enemy=game.rules.waves[row[3]]
        VStack(spacing:14){
            Text(game.rules.title).font(.title2.bold())
            Text("第 \(row[3]+1) / \(game.rules.waves.count) 波     ·     回合 \(row[4]) / \(game.rules.turns)").font(.subheadline)
            HStack(spacing:32){bar(game.rules.hero,health,game.rules.hp,.cyan);bar(enemy.name,row[1],enemy.hp,.pink)}.padding(.horizontal,18)
            SceneView(scene:scene,antialiasingMode:.multisampling4X).aspectRatio(1.75,contentMode:.fit)
            Text(info).font(.callout)
            if outcome==0{
                Text("能量 \(row[2]) / 5     ·     敌方下击 \(row[5])").font(.headline)
                HStack{ForEach(0..<3,id:\.self){id in
                    let s=game.rules.skills[id]
                    SwiftUI.Button{play(id)}label:{
                        VStack(spacing:6){
                            Text(s.name).bold()
                            Text("伤 \(s.damage)  防 \(s.guardValue)  疗 \(s.heal)").font(.caption2)
                            Text("能量 \(s.energy>0 ? "+":"")\(s.energy)").font(.caption)
                        }.lineLimit(1).minimumScaleFactor(0.55).frame(maxWidth:.infinity).padding(.vertical,13).background(Color.purple.opacity(0.38),in:RoundedRectangle(cornerRadius:14))
                    }.buttonStyle(.plain).disabled(row[7+id]<0).opacity(row[7+id]<0 ? 0.44:1)
                }}.padding(.horizontal,12)
            }else{
                Text(outcome==1 ? "战斗胜利":"防线失守").font(.title.bold())
                SwiftUI.Button("再战一局"){index=0;health=game.rules.hp;scene=Self.makeScene(game,0);info="选择技能，击破所有敌人"}.buttonStyle(.borderedProminent)
            }
        }.padding(.vertical,16).foregroundStyle(.white).frame(maxWidth:.infinity,maxHeight:.infinity)
         .background(Color(red:0.06,green:0.065,blue:0.12)).preferredColorScheme(.dark)
    }
}
