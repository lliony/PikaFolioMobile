import uniffi.pika_core.*
import java.io.File
import javax.imageio.ImageIO

fun main(args: Array<String>) {
    check(pikaCoreVersion() == "1.0.0")
    val dir = File(args.single()).apply { mkdirs() }
    val token = ExportToken()
    val edit = AssetEdits(90u,NormalizedRect(.125,.125,.75,.75),4u,1,true,false)
    val db = CatalogHandle(dir.resolve("test.db").path)
    val draft = """{"queue":["one"],"collage":true}"""
    db.saveStudioDraft(draft)
    CatalogHandle(dir.resolve("test.db").path).use {
        check(it.loadStudioDraft() == draft)
        it.clearStudioDraft()
    }
    check(db.loadStudioDraft() == null)
    val a = db.upsert("content://photos/1","Alpine.JPG",1,edit)
    val album = db.createCollection("旅程")
    db.membership(album,a.id,true)
    val query = SearchFilter(4u,1,true,"jpg",album,"alp",emptyList(),OrderBy.RATING,true)
    check(db.search(query).single().id == a.id)
    val tags = listOf(db.createTag("山"),db.createTag("雪"))
    tags.forEach { db.tagAssets(it,listOf(a.id),true) }
    check(db.tags(a.id).size == 2)
    check(db.search(query.copy(tags = tags)).single().id == a.id)
    db.tagAssets(tags.last(),listOf(a.id),false)
    check(db.search(query.copy(tags = tags)).isEmpty())
    db.deleteTag(tags.first())
    check(db.tags(a.id).isEmpty())
    val saved = db.savePreset("旅行","""{"kind":"TRAVEL","zoom":1.5}""")
    check(db.listPresets().single().id == saved)
    db.deletePreset(saved)
    check(db.listPresets().isEmpty())
    check(db.rotate(a.id).rotationDeg.toInt() == 180)
    db.membership(album,a.id,false)
    check(db.search(query).isEmpty())
    val hash = computeDhash(File("design-demos/assets/photo-kyoto.jpg").readBytes())
    db.setMetadata(a.id,"Leica","35mm","live",hash)
    check(db.listEquipment().lenses == listOf("35mm"))
    check(db.search(query.copy(collection = null,mediaKind = "live",camera = "Leica",hideRejected = true)).single().dhash == hash)
    check(db.batchRename(listOf(a.id),"{name}-{index}") == listOf("Alpine-1.JPG"))
    check(groupBursts(listOf(BurstInput("a",1,hash,false,false),BurstInput("b",3,hash,true,false))).single().cover == "b")
    repeat(31) { db.recordQuickTransfer("send","local","$it.jpg",10uL,"success",null) }
    check(db.listQuickHistory().size == 30 && db.listQuickHistory().last().filename == "1.jpg")
    check(db.diagnosticSummary().let { "发送 · 成功" in it && "local" !in it && ".jpg" !in it })
    db.clearQuickHistory()
    check(db.listQuickHistory().isEmpty())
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
    val style = FrameStyle("Leica",null,null,false,"2026-12-27",null,null,false,false,null,null,
        1.4,0.5,-0.6,CaptionLayout.SPLIT,WatermarkStyle.FILM_DATE,WatermarkPosition.BORDER_TC)
    val named = jobs.map { it.copy(style = style, filename = "山.png") }
    val resumed = exportBatch(named,dir.path,frame,opts,results,token,"{name}-{date}-{index}").single()
    check(File(checkNotNull(resumed.outputPath)).name == "山-20261227-002.png")
    val grid = CollageSpec(CollageKind.GRID,640u,12u,8u,0xffffffffu)
    val path = dir.resolve("grid.png")
    val plan = renderCollageToFile(sources,path.path,grid,FileFormat.PNG,92u,token)
    check(plan == computeCollagePlan(3u,grid))
    check(ImageIO.read(path).width == 640)
    renderCollageToFile(sources,dir.resolve("magazine.png").path,grid.copy(kind = CollageKind.MAGAZINE),FileFormat.PNG,92u,token)
    val clean = frame.copy(kind = FrameKind.NONE,captionEnabled = false)
    val plain = FrameJob("clean",sources[0],null,"","",false)
    val tiffs = exportBatch(listOf(plain),dir.path,clean,OutputSpec(FileFormat.TIFF16,92u,320u,
        preserveExif = false,adobeRgb = true),null,token)
    check(tiffs.single().outputPath != null)
    tagLivePhotoStill(sources[0].path,dir.resolve("live.jpg").path,"Pika-P3")
    System.getenv("PIKA_TEST_MP4")?.let { clip ->
        val motion = dir.resolve("motion.jpg")
        packMotionPhoto(sources[0].path,clip,motion.path,500000L)
        val info = inspectMotionPhoto(motion.path)
        check(info.presentationTimestampUs == 500000L && info.videoLength == File(clip).length().toULong())
    }
    DeviceStoreHandle(dir.resolve("devices.sqlite").path).use { devices ->
        check(deviceRegistry().count { it.status == DeviceStatus.MISSING } == 117)
        val png = devices.readDevicePng("pikafolio-camera.png")
        val rect = deviceRegistry().first().rect
        val selection = DeviceSelection("auto",null,"base")
        val model = "LEICA M11"
        val key = devices.resolveDevice(selection,model).asset
        check(key == "leica-m11.png")
        devices.importDevicePng(key,rect,png,null,"camera")
        devices.importDevicePng("",rect,png,"私有","camera")
        val pack = dir.resolve("device.pikabodies")
        val report = devices.exportPikabodies(pack.path)
        check(report.exportedCount == 1u && report.skippedCustomCount == 1u)
        devices.removeDeviceBody(key)
        check(devices.inspectPikabodies(pack.path).added == 1u)
        check(devices.importPikabodies(pack.path).added == 1u)
        val deviceStyle = FrameStyle(null,null,null,false,null,null,null,false,false,null,null,
            null,0.0,0.0,device = selection,cameraModel = model)
        val deviceJob = plain.copy(style = deviceStyle,filename = "device.png")
        val result = exportBatch(listOf(deviceJob),dir.path,clean.copy(kind = FrameKind.CAMERA_FLIP,widthPercent = 0.0),
            opts,null,token,deviceStore = devices).single()
        check(result.outputPath != null)
        println("Kotlin 设备素材包、私有过滤与取景通过")
    }
    token.cancel()
    check(exportBatch(jobs,dir.path,frame,opts,null,token).all { it.failure != null })
    token.close()
    println("Kotlin 目录、集合、编辑、筛选、批量、重试、拼图、取消通过")
}
