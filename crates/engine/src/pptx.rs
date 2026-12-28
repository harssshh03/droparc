//! Writes a PowerPoint file with one full-slide picture per page.
use crate::util::{Res, ZipOut};

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const EMU_PER_PT: f32 = 12700.0;

/// `pages`: JPEG bytes with their size in points. The slide takes the first page's shape.
pub fn from_images(pages: &[(Vec<u8>, f32, f32)]) -> Res<Vec<u8>> {
    let (_, w0, h0) = pages.first().ok_or("No pages")?;
    // PowerPoint allows slides from 1 to 56 inches.
    let k = (72.0 / w0.min(*h0)).max(1.0).min(4032.0 / w0.max(*h0));
    let (sw, sh) = ((w0 * k * EMU_PER_PT) as i64, (h0 * k * EMU_PER_PT) as i64);
    let mut z = ZipOut::new();
    let mut types = String::new();
    let mut ids = String::new();
    let mut rels = String::new();
    for (i, (jpg, w, h)) in pages.iter().enumerate() {
        let n = i + 1;
        let s = (sw as f32 / w).min(sh as f32 / h);
        let (cx, cy) = ((w * s) as i64, (h * s) as i64);
        let (x, y) = ((sw - cx) / 2, (sh - cy) / 2);
        z.add_stored(&format!("ppt/media/image{n}.jpg"), jpg)?;
        z.add(&format!("ppt/slides/slide{n}.xml"), format!("{XML}<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"{REL}\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:pic><p:nvPicPr><p:cNvPr id=\"2\" name=\"Page {n}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId2\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:spTree></p:cSld></p:sld>").as_bytes())?;
        z.add(&format!("ppt/slides/_rels/slide{n}.xml.rels"), format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/image\" Target=\"../media/image{n}.jpg\"/></Relationships>").as_bytes())?;
        types += &format!("<Override PartName=\"/ppt/slides/slide{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>");
        ids += &format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 256 + i, 10 + i);
        rels += &format!("<Relationship Id=\"rId{}\" Type=\"{REL}/slide\" Target=\"slides/slide{n}.xml\"/>", 10 + i);
    }
    let pml = "application/vnd.openxmlformats-officedocument.presentationml";
    z.add("[Content_Types].xml", format!("{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"{pml}.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"{pml}.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"{pml}.slideLayout+xml\"/><Override PartName=\"/ppt/presProps.xml\" ContentType=\"{pml}.presProps+xml\"/><Override PartName=\"/ppt/viewProps.xml\" ContentType=\"{pml}.viewProps+xml\"/><Override PartName=\"/ppt/tableStyles.xml\" ContentType=\"{pml}.tableStyles+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>{types}</Types>").as_bytes())?;
    z.add("_rels/.rels", format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"ppt/presentation.xml\"/></Relationships>").as_bytes())?;
    z.add("ppt/presentation.xml", format!("{XML}<p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"{REL}\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"{sw}\" cy=\"{sh}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>").as_bytes())?;
    z.add("ppt/_rels/presentation.xml.rels", format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/presProps\" Target=\"presProps.xml\"/><Relationship Id=\"rId3\" Type=\"{REL}/viewProps\" Target=\"viewProps.xml\"/><Relationship Id=\"rId4\" Type=\"{REL}/theme\" Target=\"theme/theme1.xml\"/><Relationship Id=\"rId5\" Type=\"{REL}/tableStyles\" Target=\"tableStyles.xml\"/>{rels}</Relationships>").as_bytes())?;
    for (name, data) in [
        ("ppt/presProps.xml", include_str!("pptx_tpl/presProps.xml")),
        ("ppt/viewProps.xml", include_str!("pptx_tpl/viewProps.xml")),
        ("ppt/tableStyles.xml", include_str!("pptx_tpl/tableStyles.xml")),
        ("ppt/theme/theme1.xml", include_str!("pptx_tpl/theme1.xml")),
        ("ppt/slideMasters/slideMaster1.xml", include_str!("pptx_tpl/slideMaster1.xml")),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", include_str!("pptx_tpl/slideMaster1.xml.rels")),
        ("ppt/slideLayouts/slideLayout1.xml", include_str!("pptx_tpl/slideLayout1.xml")),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", include_str!("pptx_tpl/slideLayout1.xml.rels")),
    ] {
        z.add(name, data.as_bytes())?;
    }
    z.finish()
}
