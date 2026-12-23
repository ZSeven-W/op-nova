import SceneKit
import SwiftUI
#if os(macOS)
import AppKit
typealias PlatformView = NSView
typealias Picture = NSImage
typealias PictureView = NSImageView
typealias Button = NSButton
#else
import UIKit
typealias PlatformView = UIView
typealias Picture = UIImage
typealias PictureView = UIImageView
typealias Button = UIButton
#endif

struct Catalog:Decodable {
    struct Item:Decodable { var name:String; var file:String }
    var title:String; var items:[Item]
}
private let resources = Bundle.main.resourceURL!.appendingPathComponent("Assets")
private let catalog = try! JSONDecoder().decode(Catalog.self, from:Data(contentsOf:resources.appendingPathComponent("index.json")))

func loadMesh(_ url:URL)throws -> SCNGeometry {
    let data=try Data(contentsOf:url,options:.mappedIfSafe)
    let n=data.withUnsafeBytes{Int($0.loadUnaligned(as:UInt32.self))}
    let count=data.withUnsafeBytes{Int($0.loadUnaligned(fromByteOffset:4,as:UInt32.self))}
    let start=8+n*36
    guard start+count*4==data.count else {throw CocoaError(.fileReadCorruptFile)}
    func channel(_ kind:SCNGeometrySource.Semantic,_ offset:Int)->SCNGeometrySource{
        SCNGeometrySource(data:data,semantic:kind,vectorCount:n,usesFloatComponents:true,componentsPerVector:3,bytesPerComponent:4,dataOffset:8+offset,dataStride:36)
    }
    let index=SCNGeometryElement(data:data.subdata(in:start..<data.count),primitiveType:.triangles,primitiveCount:count/3,bytesPerIndex:4)
    let g=SCNGeometry(sources:[channel(.vertex,0),channel(.normal,12),channel(.color,24)],elements:[index])
    let mat=SCNMaterial();mat.isDoubleSided=true;mat.lightingModel = .blinn
    mat.diffuse.contents=SCNVector3Color.white;mat.shininess=0.38;mat.specular.contents=SCNVector3Color(white:0.16,alpha:1)
    g.materials=[mat];return g
}
#if os(macOS)
typealias SCNVector3Color = NSColor
#else
typealias SCNVector3Color = UIColor
#endif

final class Viewer:PlatformView{
    let canvas=SCNView(frame:.zero)
    let picture=PictureView(frame:.zero)
    let prev=Button(frame:.zero),forwardButton=Button(frame:.zero)
    #if os(macOS)
    let caption=NSTextField(labelWithString:"")
    override var isFlipped:Bool { true }
    #else
    let caption=UILabel(frame:.zero)
    #endif
    var idx=0
    override init(frame:CGRect){
        super.init(frame:frame)
        #if os(macOS)
        wantsLayer=true;layer?.backgroundColor=NSColor(red:0.075,green:0.08,blue:0.13,alpha:1).cgColor
        caption.alignment = .center;picture.imageScaling = .scaleProportionallyUpOrDown
        caption.font=NSFont.systemFont(ofSize:16,weight:.medium)
        #else
        backgroundColor=UIColor(red:0.075,green:0.08,blue:0.13,alpha:1)
        caption.textAlignment = .center;caption.adjustsFontSizeToFitWidth=true;caption.font=UIFont.systemFont(ofSize:16,weight:.medium);picture.contentMode = .scaleAspectFit
        #endif
        caption.textColor = .white
        canvas.backgroundColor=SCNVector3Color(red:0.10,green:0.11,blue:0.17,alpha:1)
        canvas.allowsCameraControl=true;canvas.antialiasingMode = .multisampling4X
        addSubview(canvas);addSubview(picture);addSubview(caption)
        for (b,t) in [(prev,"‹"),(forwardButton,"›")] {
            #if os(macOS)
            b.title=t;b.isBordered=false;b.font=NSFont.systemFont(ofSize:28);b.contentTintColor = .white;b.target=self;b.action = #selector(turn(_:))
            b.wantsLayer=true;b.layer?.backgroundColor=NSColor(red:0.44,green:0.30,blue:0.86,alpha:1).cgColor;b.layer?.cornerRadius=12
            #else
            b.setTitle(t,for:.normal);b.titleLabel?.font=UIFont.systemFont(ofSize:29)
            b.backgroundColor=UIColor(red:0.44,green:0.30,blue:0.86,alpha:1);b.layer.cornerRadius=12
            b.addTarget(self,action:#selector(turn(_:)),for:.touchUpInside)
            #endif
            addSubview(b)
        }
        displayItem()
    }
    required init?(coder:NSCoder){fatalError()}
    @objc func turn(_ sender:Button){
        idx=(idx+(sender===forwardButton ? 1 : -1)+catalog.items.count)%catalog.items.count
        displayItem()
    }
    func displayItem(){
        let entry=catalog.items[idx]
        let title="\(entry.name)    ·    \(idx+1) / \(catalog.items.count)"
        #if os(macOS)
        caption.stringValue=title
        #else
        caption.text=title
        #endif
        let url=resources.appendingPathComponent(entry.file)
        let model=entry.file.hasSuffix(".mesh")
        canvas.isHidden = !model;picture.isHidden=model
        if model{
            picture.image=nil;let scene=SCNScene()
            if let geometry=try? loadMesh(url){
                let item=SCNNode(geometry:geometry)
                item.eulerAngles=SCNVector3(0.18,-0.43,0);scene.rootNode.addChildNode(item)
            }
            let camera=SCNNode();camera.camera=SCNCamera();camera.camera?.fieldOfView=45
            camera.position=SCNVector3(0,0,3.15);scene.rootNode.addChildNode(camera)
            for (kind,intensity) in [(SCNLight.LightType.ambient,540.0),(.directional,880.0)]{
                let n=SCNNode();n.light=SCNLight();n.light?.type=kind;n.light?.intensity=CGFloat(intensity)
                n.eulerAngles=SCNVector3(-0.57,-0.44,0);scene.rootNode.addChildNode(n)
            }
            canvas.scene=scene;canvas.pointOfView=camera;canvas.defaultCameraController.target=SCNVector3Zero
        }else{picture.image=Picture(contentsOfFile:url.path);canvas.scene=nil}
    }
    #if os(macOS)
    override func layout(){super.layout();arrange()}
    #else
    override func layoutSubviews(){super.layoutSubviews();arrange()}
    #endif
    func arrange(){
        let w=bounds.width,h=bounds.height
        let y=h-safeAreaInsets.bottom-72
        let top=safeAreaInsets.top
        canvas.frame=CGRect(x:0,y:top,width:w,height:max(0,y-top));picture.frame=canvas.frame
        let short=min(canvas.bounds.width,canvas.bounds.height)
        canvas.pointOfView?.camera?.projectionDirection = canvas.bounds.width<canvas.bounds.height ? .horizontal : .vertical
        if short>0{canvas.pointOfView?.camera?.fieldOfView=45}
        caption.frame=CGRect(x:76,y:y+22,width:max(w-152,1),height:26)
        prev.frame=CGRect(x:18,y:y+12,width:48,height:44);forwardButton.frame=CGRect(x:w-66,y:y+12,width:48,height:44)
    }
}
#if os(macOS)
final class Host:NSObject,NSApplicationDelegate{
    var window:NSWindow!
    func applicationDidFinishLaunching(_ notification:Notification){
        let rect=NSRect(x:0,y:0,width:900,height:720)
        window=NSWindow(contentRect:rect,styleMask:[.titled,.closable,.miniaturizable,.resizable],backing:.buffered,defer:false)
        window.title=catalog.title;window.minSize=NSSize(width:390,height:550)
        if let play=loadBattle(){
            window.contentView=NSHostingView(rootView:BattleView(game:play))
        }else{window.contentView=Viewer(frame:rect)}
        window.center();window.makeKeyAndOrderFront(nil);NSApp.activate(ignoringOtherApps:true)
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender:NSApplication)->Bool{true}
}
let app=NSApplication.shared,delegate=Host();app.delegate=delegate;app.setActivationPolicy(.regular);app.run()
#else
class MainController:UIViewController{
    override func loadView(){view=Viewer(frame:UIScreen.main.bounds)}
}
final class SceneHost:UIResponder,UIWindowSceneDelegate{
    var window:UIWindow?
    func scene(_ scene:UIScene,willConnectTo session:UISceneSession,options connectionOptions:UIScene.ConnectionOptions){
        guard let winScene=scene as? UIWindowScene else{return}
        let win=UIWindow(windowScene:winScene)
        if let play=loadBattle(){win.rootViewController=UIHostingController(rootView:BattleView(game:play))}else{win.rootViewController=MainController()}
        window=win
        win.makeKeyAndVisible()
    }
}
class Host:UIResponder,UIApplicationDelegate{
    func application(_ application:UIApplication,configurationForConnecting session:UISceneSession,options:UIScene.ConnectionOptions)->UISceneConfiguration{
        let config=UISceneConfiguration(name:"Forge",sessionRole:session.role)
        config.delegateClass=SceneHost.self
        return config
    }
}
UIApplicationMain(CommandLine.argc,CommandLine.unsafeArgv,nil,NSStringFromClass(Host.self))
#endif
