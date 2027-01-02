//! The choices someone can make when exporting a model.
//!
//! Each format only has the controls that change something in its files. Both
//! apps build their export window from this list, so they always offer the same.

/// The value of a switch that is on, and of one that is off.
const ON: &str = "yes";
const OFF: &str = "no";

pub enum ControlKind {
    /// One of several values. Each has the text that people see.
    Choice(&'static [(&'static str, &'static str)]),
    Switch,
    Number { lowest: f32, highest: f32 },
}

pub struct ExportControl {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: ControlKind,
    /// The value it has until someone changes it.
    pub start: &'static str,
}

const PARTS: ExportControl = ExportControl {
    id: "parts",
    label: "Parts",
    kind: ControlKind::Choice(&[("all", "All"), ("visible", "Visible"), ("active", "Active")]),
    start: "all",
};
const SCALE: ExportControl = ExportControl {
    id: "scale",
    label: "Scale",
    kind: ControlKind::Number { lowest: 0.0001, highest: 10000.0 },
    start: "1",
};
const UNIT: ExportControl = ExportControl {
    id: "unit",
    label: "Unit",
    kind: ControlKind::Choice(&[("m", "m"), ("cm", "cm"), ("mm", "mm"), ("in", "in"), ("ft", "ft")]),
    start: "m",
};
const Y_UP: ExportControl = ExportControl {
    id: "up",
    label: "Up axis",
    kind: ControlKind::Choice(&[("y", "Y"), ("z", "Z")]),
    start: "y",
};
const Z_UP: ExportControl = ExportControl { start: "z", ..Y_UP };
const CONTENTS: ExportControl = ExportControl {
    id: "contents",
    label: "Contents",
    kind: ControlKind::Choice(&[("binary", "Binary"), ("text", "Text")]),
    start: "binary",
};
const BUFFER: ExportControl = ExportControl {
    id: "buffer",
    label: "Shapes",
    kind: ControlKind::Choice(&[("inside", "In the file"), ("beside", "In a .bin file")]),
    start: "inside",
};
const TRIANGLES: ExportControl = switch("triangles", "Turn faces into triangles", OFF);
const NORMALS: ExportControl = switch("normals", "Normals", ON);
const UVS: ExportControl = switch("uvs", "UV layouts", ON);
const COLORS: ExportControl = switch("colors", "Colours and shine", ON);
const COLORS_BESIDE: ExportControl = ExportControl { label: "Colours and shine, in an .mtl file", ..COLORS };

const fn switch(id: &'static str, label: &'static str, start: &'static str) -> ExportControl {
    ExportControl { id, label, kind: ControlKind::Switch, start }
}

/// The controls of a format, in the order that the apps show them.
pub fn controls_for(ending: &str) -> Vec<ExportControl> {
    match ending {
        "obj" => vec![PARTS, SCALE, UNIT, Y_UP, TRIANGLES, NORMALS, UVS, COLORS_BESIDE],
        "fbx" => vec![PARTS, SCALE, CONTENTS, TRIANGLES, NORMALS, UVS, COLORS],
        "glb" => vec![PARTS, SCALE, NORMALS, UVS, COLORS],
        "gltf" => vec![PARTS, SCALE, BUFFER, NORMALS, UVS, COLORS],
        "stl" => vec![PARTS, SCALE, UNIT, Z_UP, CONTENTS],
        "ply" => vec![PARTS, SCALE, UNIT, Z_UP, CONTENTS, TRIANGLES, UVS],
        "3mf" => vec![PARTS, SCALE, COLORS],
        "usdz" | "usdc" | "usda" => vec![PARTS, SCALE, Z_UP, TRIANGLES, NORMALS, UVS, COLORS],
        "dae" | "x3d" => vec![PARTS, SCALE, TRIANGLES, NORMALS, UVS, COLORS],
        "3ds" => vec![PARTS, SCALE, UNIT, UVS, COLORS],
        "x" => vec![PARTS, SCALE, UNIT, TRIANGLES, NORMALS, UVS],
        "stp" => vec![PARTS, SCALE],
        _ => Vec::new(),
    }
}

/// What someone should know about a format before choosing it.
pub fn note_for(ending: &str) -> &'static str {
    match ending {
        "obj" => "The file doesn't say its unit or which way is up, so choose what the other program expects.",
        "fbx" => "Always in centimetres with Y up, which other programs take care of.",
        "glb" | "gltf" => "Always in metres with Y up. Faces become triangles.",
        "stl" => {
            "Only holds the shape, made of triangles. A binary file joins all parts into one. \
             Programs for 3D printing expect millimetres."
        },
        "ply" => "Holds everything as one object, without names or colours.",
        "3mf" => "For 3D printing. Always in millimetres, made of triangles and without UV layouts.",
        "usdz" | "usdc" | "usda" => "Always in metres. The file says which way is up.",
        "dae" | "x3d" => "Always in metres with Y up.",
        "3ds" => "An older format. Z is up, and faces become triangles.",
        "x" => "An older format. Y is up, and every part comes out white.",
        "stp" => "For CAD programs. Always in millimetres, with a flat triangle for every piece of the surface.",
        _ => "",
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum PartChoice {
    All,
    Visible,
    Active,
}

/// What was chosen. A format without some control keeps the value from `new`.
pub struct ExportOptions {
    pub parts: PartChoice,
    pub scale: f32,
    pub unit_in_metres: f64,
    pub is_y_up: bool,
    pub is_text: bool,
    pub has_separate_buffer: bool,
    pub has_only_triangles: bool,
    pub has_normals: bool,
    pub has_uvs: bool,
    pub has_colors: bool,
}

impl ExportOptions {
    fn new() -> ExportOptions {
        ExportOptions {
            parts: PartChoice::All,
            scale: 1.0,
            unit_in_metres: 1.0,
            is_y_up: false,
            is_text: false,
            has_separate_buffer: false,
            has_only_triangles: false,
            has_normals: true,
            has_uvs: true,
            has_colors: true,
        }
    }

    /// Reads the choices for a format. The text has one on each line, such as
    /// "unit mm" or "uvs no". Controls that it leaves out keep their start value.
    pub fn read(ending: &str, text: &str) -> Result<ExportOptions, String> {
        let controls = controls_for(ending);
        let mut options = ExportOptions::new();
        for control in &controls {
            options.set(control, control.start)?;
        }
        for line in text.lines() {
            let (id, value) = line.split_once(' ').unwrap_or((line, ""));
            let Some(control) = controls.iter().find(|control| control.id == id) else {
                return Err(format!("A .{ending} file has no option called \"{id}\"."));
            };
            options.set(control, value)?;
        }
        Ok(options)
    }

    fn set(&mut self, control: &ExportControl, value: &str) -> Result<(), String> {
        check_value(control, value)?;
        let is_on = value == ON;
        match control.id {
            "parts" => {
                self.parts = match value {
                    "visible" => PartChoice::Visible,
                    "active" => PartChoice::Active,
                    _ => PartChoice::All,
                }
            }
            // The check above has made sure that this is a number.
            "scale" => self.scale = value.parse().unwrap_or(1.0),
            "unit" => {
                self.unit_in_metres = match value {
                    "cm" => 0.01,
                    "mm" => 0.001,
                    "in" => 0.0254,
                    "ft" => 0.3048,
                    _ => 1.0,
                }
            }
            "up" => self.is_y_up = value == "y",
            "contents" => self.is_text = value == "text",
            "buffer" => self.has_separate_buffer = value == "beside",
            "triangles" => self.has_only_triangles = is_on,
            "normals" => self.has_normals = is_on,
            "uvs" => self.has_uvs = is_on,
            "colors" => self.has_colors = is_on,
            unknown => return Err(format!("The option \"{unknown}\" does nothing yet.")),
        }
        Ok(())
    }
}

fn check_value(control: &ExportControl, value: &str) -> Result<(), String> {
    match &control.kind {
        ControlKind::Choice(choices) => {
            if !choices.iter().any(|(choice, _)| *choice == value) {
                return Err(format!("{} can't be \"{value}\".", control.label));
            }
        }
        ControlKind::Switch => {
            if value != ON && value != OFF {
                return Err(format!("{} can only be \"{ON}\" or \"{OFF}\".", control.label));
            }
        }
        ControlKind::Number { lowest, highest } => {
            let is_allowed = value.parse().is_ok_and(|number: f32| number >= *lowest && number <= *highest);
            if !is_allowed {
                return Err(format!("{} must be a number from {lowest} to {highest}.", control.label));
            }
        }
    }
    Ok(())
}
