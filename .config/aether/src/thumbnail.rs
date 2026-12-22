use super::*;
use gtk::gdk_pixbuf::Pixbuf;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::unix::fs::MetadataExt;

pub struct Thumbnail {
    width: i32,
    height: i32,
    alpha: bool,
    stride: usize,
    pixels: glib::Bytes,
}
impl Thumbnail {
    pub fn texture(&self) -> gdk::MemoryTexture {
        let format = if self.alpha {
            gdk::MemoryFormat::R8g8b8a8
        } else {
            gdk::MemoryFormat::R8g8b8
        };
        gdk::MemoryTexture::new(self.width, self.height, format, &self.pixels, self.stride)
    }
}

pub fn load(source: &Path, dir: &Path) -> Result<Thumbnail> {
    let meta = source.metadata()?;
    ensure!(meta.is_file(), "Not a wallpaper file");
    let mut key = DefaultHasher::new();
    (source, meta.ino(), meta.len(), meta.modified()?).hash(&mut key);
    let cache = dir.join(format!("{:016x}.png", key.finish()));
    let pic = match Pixbuf::from_file(&cache) {
        Ok(pic) if pic.width() <= 320 && pic.height() <= 180 => pic,
        _ => {
            let pic = Pixbuf::from_file_at_scale(source, 320, 180, true)?;
            // Cache failures (e.g. a read-only home) must not break the picker.
            if fs::create_dir_all(dir).is_ok()
                && let Ok(data) = pic.save_to_bufferv("png", &[("compression", "2")])
            {
                let _ = atomic(&cache, &data);
            }
            pic
        }
    };
    Ok(Thumbnail {
        width: pic.width(),
        height: pic.height(),
        alpha: pic.has_alpha(),
        stride: pic.rowstride() as usize,
        pixels: pic.read_pixel_bytes(),
    })
}

#[test]
fn caches_and_invalidates() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("image.ppm");
    let cache = temp.path().join("thumbs");
    fs::write(&file, b"P6\n1 1\n255\nabc")?;
    let first = load(&file, &cache)?;
    let path = fs::read_dir(&cache)?.next().unwrap()?.path();
    let inode = path.metadata()?.ino();
    let second = load(&file, &cache)?;
    assert_eq!(inode, path.metadata()?.ino());
    assert_eq!(first.width, second.width);
    fs::write(&path, b"broken")?;
    assert_eq!(load(&file, &cache)?.width, first.width);
    fs::write(&file, b"P6\n2 1\n255\nabcdef")?;
    assert_ne!(load(&file, &cache)?.width, first.width);
    Ok(())
}
