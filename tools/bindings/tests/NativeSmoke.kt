import uniffi.pika_core.*
import java.io.File
import javax.imageio.ImageIO

fun main(args: Array<String>) {
    val dir = File(args.single()).apply { mkdirs() }
    val token = ExportToken()
    val edit = AssetEdits(90u,NormalizedRect(.125,.125,.75,.75),4u,1,true,false)
    val db = CatalogHandle(dir.resolve("test.db").path)
    val a = db.upsert("content://photos/1","Alpine.JPG",1,edit)
    val album = db.createCollection("旅程")
    db.membership(album,a.id,true)
    val query = SearchFilter(4u,1,true,"jpg",album,"alp",OrderBy.RATING,true)
    check(db.search(query).single().id == a.id)
    check(db.rotate(a.id).rotationDeg.toInt() == 180)
    db.membership(album,a.id,false)
    check(db.search(query).isEmpty())
    db.close()
    val frame = FrameSpec(FrameKind.BRAND,8.0,0xffffffffu,2.2,true)
    val sources = listOf("kyoto","alpine","arch").map { PhotoSource("design-demos/assets/photo-$it.jpg",edit) }
    val jobs = sources.mapIndexed { i, src ->
        FrameJob(i.toString(),src,if (i == 0) null else frame.copy(kind = FrameKind.FUJI_RECIPE),
            "LEICA M11  Summilux 35mm\n35mm  f/2  1/500s  ISO 160","PikaFolio",false)
    }
    val opts = OutputSpec(FileFormat.PNG,92u,800u)
    val broken = jobs.toMutableList()
    broken[1] = jobs[1].copy(source = PhotoSource("missing",edit))
    val results = exportBatch(broken,dir.path,frame,opts,null,token)
    check(results.count { it.failure != null } == 1)
    val retry = exportBatch(jobs,dir.path,frame,opts,results,token)
    check(retry.single().id == "1" && retry.single().outputPath != null)
    val grid = CollageSpec(CollageKind.GRID,640u,12u,8u,0xffffffffu)
    val path = dir.resolve("grid.png")
    val plan = renderCollageToFile(sources,path.path,grid,FileFormat.PNG,92u,token)
    check(plan == computeCollagePlan(3u,grid))
    check(ImageIO.read(path).width == 640)
    renderCollageToFile(sources,dir.resolve("magazine.png").path,grid.copy(kind = CollageKind.MAGAZINE),FileFormat.PNG,92u,token)
    token.cancel()
    check(exportBatch(jobs,dir.path,frame,opts,null,token).all { it.failure != null })
    token.close()
    println("Kotlin 目录、集合、编辑、筛选、批量、重试、拼图、取消通过")
}
