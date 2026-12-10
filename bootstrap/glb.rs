pub mod glb {
    use super::json::{self, Value};
    use std::sync::Arc;
    struct Accessor {
        offset: usize,
        stride: usize,
        count: usize,
    }
    struct Attribute {
        view: Accessor,
        width: usize,
        channels: usize,
    }
    struct Primitive {
        material: Option<usize>,
        uv: [Option<Attribute>; 2],
        color: Option<Attribute>,
        positions: Accessor,
        indices: Option<Accessor>,
    }
    struct BaseColorTexture {
        data: std::ops::Range<usize>,
        uv_set: u64,
        png: bool,
    }
    pub struct Model {
        materials: Vec<Option<BaseColorTexture>>,
        bytes: Vec<u8>,
        meshes: Vec<Vec<Primitive>>,
    }
    pub type Handle = Arc<Model>;

    fn u32_at(data: &[u8], offset: usize) -> usize {
        u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) as usize
    }
    fn optional_uint(obj: &Value, key: &str, default: usize) -> Result<usize, String> {
        Ok(obj
            .optional(key)?
            .map(Value::uint)
            .transpose()?
            .unwrap_or(default))
    }
    fn positions(
        doc: &Value,
        primitive: &Value,
        bin: usize,
        size: usize,
    ) -> Result<Accessor, String> {
        let id = primitive.field("attributes")?.field("POSITION")?.uint()?;
        let a = doc
            .field("accessors")?
            .list()?
            .get(id)
            .ok_or("missing POSITION accessor")?;
        if a.field("componentType")?.uint()? != 5126
            || a.field("type")?.text()? != "VEC3"
            || a.optional("sparse")?.is_some()
        {
            return Err("expected dense FLOAT VEC3 positions".into());
        }
        layout(doc, a, bin, size, 12, 4, true)
    }
    fn layout(
        doc: &Value,
        a: &Value,
        bin: usize,
        size: usize,
        element: usize,
        alignment: usize,
        vertex: bool,
    ) -> Result<Accessor, String> {
        let view_id = a.field("bufferView")?.uint()?;
        let v = doc
            .field("bufferViews")?
            .list()?
            .get(view_id)
            .ok_or("missing buffer view")?;
        if v.field("buffer")?.uint()? != 0 {
            return Err("expected embedded GLB buffer".into());
        }
        let view = optional_uint(v, "byteOffset", 0)?;
        let length = v.field("byteLength")?.uint()?;
        let local = optional_uint(a, "byteOffset", 0)?;
        if !vertex && v.optional("byteStride")?.is_some() {
            return Err("unexpected index stride".into());
        }
        let stride = optional_uint(v, "byteStride", element)?;
        let count = a.field("count")?.uint()?;
        if view > size
            || length > size - view
            || local > length
            || !(element..=252).contains(&stride)
            || stride % alignment != 0
            || (view + local) % alignment != 0
            || count == 0
            || length - local < element
            || count - 1 > (length - local - element) / stride
        {
            return Err("invalid GLB accessor range".into());
        }
        Ok(Accessor {
            offset: bin + view + local,
            stride,
            count,
        })
    }
    fn index_value(bytes: &[u8], a: &Accessor, i: usize) -> u32 {
        let start = a.offset + i * a.stride;
        match a.stride {
            1 => u32::from(bytes[start]),
            2 => u32::from(u16::from_le_bytes(
                bytes[start..start + 2].try_into().unwrap(),
            )),
            _ => u32_at(bytes, start) as u32,
        }
    }

    fn attribute(
        doc: &Value,
        def: &Value,
        key: &str,
        base: usize,
        size: usize,
        count: usize,
    ) -> Result<Option<Attribute>, String> {
        let Some(id) = def.field("attributes")?.optional(key)? else {
            return Ok(None);
        };
        let a = doc
            .field("accessors")?
            .list()?
            .get(id.uint()?)
            .ok_or("missing vertex accessor")?;
        let channels = match (key, a.field("type")?.text()?) {
            ("COLOR_0", "VEC3") => 3,
            ("COLOR_0", "VEC4") => 4,
            ("TEXCOORD_0" | "TEXCOORD_1", "VEC2") => 2,
            _ => return Err(format!("invalid {key} shape")),
        };
        let width = match a.field("componentType")?.uint()? {
            5121 => 1,
            5123 => 2,
            5126 => 4,
            _ => return Err(format!("invalid {key} component type")),
        };
        let normalized = match a.optional("normalized")? {
            Some(Value::Bool(b)) => *b,
            None => false,
            _ => return Err("invalid normalized flag".into()),
        };
        if normalized != (width < 4) || a.optional("sparse")?.is_some() {
            return Err(format!("unsupported {key} encoding"));
        }
        let view = layout(doc, a, base, size, width * channels, width, true)?;
        if view.count != count {
            return Err(format!("{key} count differs from POSITION"));
        }
        Ok(Some(Attribute {
            view,
            width,
            channels,
        }))
    }

    fn primitive(
        doc: &Value,
        def: &Value,
        bytes: &[u8],
        base: usize,
        size: usize,
    ) -> Result<Primitive, String> {
        if optional_uint(def, "mode", 4)? != 4 {
            return Err("expected triangle primitive".into());
        }
        let positions = positions(doc, def, base, size)?;
        let indices = if let Some(id) = def.optional("indices")? {
            let a = doc
                .field("accessors")?
                .list()?
                .get(id.uint()?)
                .ok_or("missing index accessor")?;
            if a.field("type")?.text()? != "SCALAR" || a.optional("sparse")?.is_some() {
                return Err("expected dense scalar indices".into());
            }
            let width = match a.field("componentType")?.uint()? {
                5121 => 1,
                5123 => 2,
                5125 => 4,
                _ => return Err("invalid index component type".into()),
            };
            let view = layout(doc, a, base, size, width, width, false)?;
            for i in 0..view.count {
                if index_value(bytes, &view, i) as usize >= positions.count {
                    return Err("vertex index out of range".into());
                }
            }
            Some(view)
        } else {
            None
        };
        let (uv0, uv1, color) = (
            attribute(doc, def, "TEXCOORD_0", base, size, positions.count)?,
            attribute(doc, def, "TEXCOORD_1", base, size, positions.count)?,
            attribute(doc, def, "COLOR_0", base, size, positions.count)?,
        );
        Ok(Primitive {
            material: def.optional("material")?.map(Value::uint).transpose()?,
            positions,
            indices,
            uv: [uv0, uv1],
            color,
        })
    }
    fn materials(
        doc: &Value,
        base: usize,
        size: usize,
    ) -> Result<Vec<Option<BaseColorTexture>>, String> {
        let mut result = Vec::new();
        let Some(list) = doc.optional("materials")? else {
            return Ok(result);
        };
        for material in list.list()? {
            let texture = material
                .optional("pbrMetallicRoughness")?
                .map(|p| p.optional("baseColorTexture"))
                .transpose()?
                .flatten();
            let Some(info) = texture else {
                result.push(None);
                continue;
            };
            let texture = doc
                .field("textures")?
                .list()?
                .get(info.field("index")?.uint()?)
                .ok_or("missing base-color texture")?;
            let image = doc
                .field("images")?
                .list()?
                .get(texture.field("source")?.uint()?)
                .ok_or("missing base-color image")?;
            let id = image.field("bufferView")?.uint()?;
            let view = doc
                .field("bufferViews")?
                .list()?
                .get(id)
                .ok_or("missing base-color buffer view")?;
            let offset = optional_uint(view, "byteOffset", 0)?;
            let length = view.field("byteLength")?.uint()?;
            if view.field("buffer")?.uint()? != 0 || offset > size || length > size - offset {
                return Err("invalid image buffer range".into());
            }
            result.push(Some(BaseColorTexture {
                data: base + offset..base + offset + length,
                uv_set: optional_uint(info, "texCoord", 0)? as u64,
                png: image.field("mimeType")?.text()? == "image/png",
            }));
        }
        Ok(result)
    }
    pub fn parse(bytes: Vec<u8>) -> Result<Handle, String> {
        if bytes.len() < 20
            || &bytes[..4] != b"glTF"
            || u32_at(&bytes, 4) != 2
            || u32_at(&bytes, 8) != bytes.len()
        {
            return Err("invalid GLB v2 header".into());
        }
        let mut pos = 12;
        let mut doc = None;
        let mut bin = None;
        while pos < bytes.len() {
            if bytes.len() - pos < 8 {
                return Err("truncated GLB chunk".into());
            }
            let length = u32_at(&bytes, pos);
            let kind = &bytes[pos + 4..pos + 8];
            pos += 8;
            if length % 4 != 0 || length > bytes.len() - pos {
                return Err("invalid GLB chunk length".into());
            }
            match kind {
                b"JSON" if pos == 20 => doc = Some(json::parse(&bytes[pos..pos + length])?),
                b"BIN\0" if doc.is_some() && bin.is_none() => bin = Some((pos, length)),
                b"JSON" | b"BIN\0" => return Err("invalid GLB chunk order".into()),
                _ if doc.is_none() => return Err("expected GLB JSON first".into()),
                _ => (),
            }
            pos += length;
        }
        let doc = doc.ok_or("missing GLB document")?;
        if doc.field("asset")?.field("version")?.text()? != "2.0" {
            return Err("expected glTF 2.0".into());
        }
        let (base, size) = bin.ok_or("missing embedded geometry")?;
        let buffer = doc
            .field("buffers")?
            .list()?
            .first()
            .ok_or("missing GLB buffer")?;
        let declared = buffer.field("byteLength")?.uint()?;
        if buffer.optional("uri")?.is_some() || declared > size || size - declared > 3 {
            return Err("invalid GLB binary buffer".into());
        }
        let materials = materials(&doc, base, declared)?;
        let mut meshes = Vec::new();
        for mesh in doc.field("meshes")?.list()? {
            let mut primitives = Vec::new();
            for def in mesh.field("primitives")?.list()? {
                let primitive = primitive(&doc, def, &bytes, base, declared)?;
                if primitive.material.is_some_and(|i| i >= materials.len()) {
                    return Err("missing primitive material".into());
                }
                primitives.push(primitive);
            }
            meshes.push(primitives);
        }
        Ok(Arc::new(Model {
            bytes,
            meshes,
            materials,
        }))
    }

    impl Model {
        fn primitive(&self, mesh: u64, primitive: u64) -> &Primitive {
            let mesh = usize::try_from(mesh).expect("mesh index overflow");
            let primitive = usize::try_from(primitive).expect("primitive index overflow");
            &self.meshes[mesh][primitive]
        }
        fn base_color(&self, mesh: u64, primitive: u64) -> Option<&BaseColorTexture> {
            let id = self.primitive(mesh, primitive).material?;
            self.materials[id].as_ref()
        }
        pub fn base_image(&self, mesh: u64, primitive: u64) -> Result<super::Image, String> {
            let t = self
                .base_color(mesh, primitive)
                .ok_or("no base-color texture")?;
            if !t.png {
                return Err("expected embedded PNG base-color image".into());
            }
            super::png::decode(&self.bytes[t.data.clone()]).map_err(String::from)
        }
        pub fn base_uv_set(&self, mesh: u64, primitive: u64) -> Option<u64> {
            self.base_color(mesh, primitive).map(|t| t.uv_set)
        }
        pub fn count(&self, mesh: u64, primitive: u64) -> u64 {
            self.primitive(mesh, primitive).positions.count as u64
        }
        pub fn index_count(&self, mesh: u64, primitive: u64) -> u64 {
            let p = self.primitive(mesh, primitive);
            p.indices.as_ref().unwrap_or(&p.positions).count as u64
        }
        pub fn index(&self, mesh: u64, primitive: u64, i: u64) -> u64 {
            assert!(
                i < self.index_count(mesh, primitive),
                "index outside primitive"
            );
            match &self.primitive(mesh, primitive).indices {
                Some(a) => u64::from(index_value(&self.bytes, a, i as usize)),
                None => i,
            }
        }
        pub fn channel(&self, mesh: u64, primitive: u64, vertex: u64, set: u64, axis: u64) -> f32 {
            let p = self.primitive(mesh, primitive);
            assert!(
                vertex < p.positions.count as u64,
                "vertex outside primitive"
            );
            let (attr, fallback) = match set {
                0 | 1 if axis < 2 => (&p.uv[set as usize], 0.0),
                2 if axis < 4 => (&p.color, 1.0),
                _ => panic!("invalid attribute channel"),
            };
            let Some(a) = attr else { return fallback };
            if axis >= a.channels as u64 {
                return fallback;
            }
            let i = a.view.offset + vertex as usize * a.view.stride + axis as usize * a.width;
            match a.width {
                1 => f32::from(self.bytes[i]) / 255.0,
                2 => {
                    f32::from(u16::from_le_bytes(self.bytes[i..i + 2].try_into().unwrap()))
                        / 65535.0
                }
                _ => f32::from_bits(u32_at(&self.bytes, i) as u32),
            }
        }
        pub fn position(&self, mesh: u64, primitive: u64, vertex: u64, axis: u64) -> f32 {
            let a = &self.primitive(mesh, primitive).positions;
            assert!(
                vertex < a.count as u64 && axis < 3,
                "vertex coordinate out of bounds"
            );
            f32::from_bits(u32_at(
                &self.bytes,
                a.offset + vertex as usize * a.stride + axis as usize * 4,
            ) as u32)
        }
    }
}
pub async fn rv_load_glb(path: String) -> glb::Handle {
    worker(move || {
        read_asset_file(&path)
            .and_then(glb::parse)
            .unwrap_or_else(|e| panic!("{path}: {e}"))
    })
    .await
}
pub async fn rv_position_count(model: glb::Handle, mesh: u64, primitive: u64) -> u64 {
    model.count(mesh, primitive)
}
pub async fn rv_position_axis(
    model: glb::Handle,
    mesh: u64,
    primitive: u64,
    vertex: u64,
    axis: u64,
) -> f32 {
    model.position(mesh, primitive, vertex, axis)
}

pub async fn rv_index_count(model: glb::Handle, mesh: u64, primitive: u64) -> u64 {
    model.index_count(mesh, primitive)
}
pub async fn rv_vertex_index(model: glb::Handle, mesh: u64, primitive: u64, i: u64) -> u64 {
    model.index(mesh, primitive, i)
}

pub async fn rv_vertex_channel(
    model: glb::Handle,
    mesh: u64,
    primitive: u64,
    vertex: u64,
    set: u64,
    axis: u64,
) -> f32 {
    model.channel(mesh, primitive, vertex, set, axis)
}
pub async fn rv_uv_axis(
    model: glb::Handle,
    mesh: u64,
    primitive: u64,
    vertex: u64,
    set: u64,
    axis: u64,
) -> f32 {
    assert!(set < 2, "expected UV set zero or one");
    model.channel(mesh, primitive, vertex, set, axis)
}

pub async fn rv_base_image(asset: glb::Handle, mesh: u64, primitive: u64) -> Image {
    worker(move || {
        asset
            .base_image(mesh, primitive)
            .unwrap_or_else(|e| panic!("{e}"))
    })
    .await
}
pub async fn rv_has_base_image(asset: glb::Handle, mesh: u64, primitive: u64) -> bool {
    asset.base_uv_set(mesh, primitive).is_some()
}
pub async fn rv_base_uv_set(asset: glb::Handle, mesh: u64, primitive: u64) -> u64 {
    asset
        .base_uv_set(mesh, primitive)
        .expect("no base-color texture")
}
