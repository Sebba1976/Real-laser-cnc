export interface Point { x: number; y: number }
export type Path = Point[];
export interface Profile {
  name: string; x_max: number; y_max: number; z_min: number; z_max: number;
  units: "mm" | "inch"; origin_corner: "front_left" | "front_right" | "rear_left" | "rear_right";
  max_feed_rate: number; max_rapid_rate: number; max_spindle_rpm: number;
  dialect: "grbl_1_1" | "grblhal" | "fluidnc";
  machine_options: { laser_module:string;laser_enabled: boolean; spindle_enabled: boolean; has_z_axis: boolean; estop_connected: boolean; estop_contact: "NO" | "NC" };
  dual_y: { has_dual_y: boolean; slave_axis_letter: "Y2" | "A" | "B";
    squaring_mode: "FirmwareAuto" | "DualSwitchManual" | "Disabled";
    y1_pulloff_mm: number; y2_pulloff_mm: number; squaring_feed_rate: number;
    firmware_calibration_verified: boolean; independent_axis_homing_verified: boolean };
}
export type Offset = "Inside" | "Outside" | "OnLine";
export type CncKind = { Contour: { offset: Offset } } | { Profile: { offset: Offset } } | { Pocket: { stepover: number } } | "Drill";
export type Laser = { mode: "laser"; kind: "Cut" | "Engrave"; power_percent: number; speed: number; passes: number; z_focus_offset: number; power_mode: "Dynamic" | "Constant" };
export type Cnc = { mode: "cnc"; kind: CncKind; speed: number; safe_z: number; plunge_feed_rate: number; z_step_down: number; target_z_depth: number; spindle_rpm: number; tool_diameter: number };
export type Operation = Laser | Cnc;
export interface Layer { id: string; name: string; color: string; enabled: boolean; paths: Path[]; operation: Operation }
export interface MachinePresetScope { laser_module:string;name:string;dialect:Profile['dialect'];x_max:number;y_max:number;z_min:number;z_max:number;max_feed_rate:number;has_z_axis:boolean }
export interface LaserPreset { id:string;name:string;material:string;thickness_mm:number|null;notes:string;color:string;machine_scope:MachinePresetScope|null;operation:Laser }
export type PresetTarget='selected'|'new'|'copy';
export const scopeForProfile=(p:Profile):MachinePresetScope=>({laser_module:p.machine_options.laser_module??'',name:p.name,dialect:p.dialect,x_max:p.x_max,y_max:p.y_max,z_min:p.z_min,z_max:p.z_max,max_feed_rate:p.max_feed_rate,has_z_axis:p.machine_options.has_z_axis});
export const scopeMatchesProfile=(scope:MachinePresetScope,p:Profile)=>{const expected=scopeForProfile(p);return (Object.keys(expected) as (keyof MachinePresetScope)[]).every(key=>key==='laser_module'?(scope.laser_module??'')===expected.laser_module:scope[key]===expected[key]);};
export interface MachineStarter {id:string;name:string;source_url:string;notes:string;adjustments:string[];x_mm:number|null;y_mm:number|null;z_travel_mm:number|null}
export interface MaterialStarter {id:string;name:string;module_id:string;material:string;thickness_mm:number|null;speed:number;power_percent:number;passes:number;kind:Laser['kind'];power_mode:Laser['power_mode'];source_url:string;notes:string}
export interface StarterCatalog {reviewed:string;machines:MachineStarter[];modules:{id:string;name:string;optical_watts:number}[];materials:MaterialStarter[]}
export const laserColor=(kind:Laser['kind'])=>kind==='Cut'?'#f87171':'#38bdf8';
export interface LimitSwitches { x: boolean | null; y1: boolean | null; y2: boolean | null; z: boolean | null }
export interface Status { connected: boolean; state: string; mpos: [number, number, number]; wpos: [number, number, number]; y2: number | null; homed: boolean; busy: boolean; connection: string; limits?: LimitSwitches; limits_sampled_at_ms?: number | null }
export interface ConsoleLine { direction: string; line: string }
export interface ControllerSettings { values: Record<string,string>; firmware:string[]; warnings:string[] }
export interface Preview { gcode: string; moves: { layer_id: string; from: number[]; to: number[]; rapid: boolean }[]; line_count: number; estimated_seconds:number; z_bounds:[number,number]; modes:string[]; soft_limits_validated:boolean }
export const laserDefaults = (): Laser => ({ mode: "laser", kind: "Cut", power_percent: 25, speed: 1000, passes: 1, z_focus_offset: 0, power_mode: "Dynamic" });
export const cncDefaults = (): Cnc => ({ mode: "cnc", kind: { Contour: { offset: "OnLine" } }, speed: 800, safe_z: 5, plunge_feed_rate: 120, z_step_down: 2, target_z_depth: -5, spindle_rpm: 12000, tool_diameter: 3 });
export const disconnected: Status = { connected: false, state: "Disconnected", mpos: [0, 0, 0], wpos: [0, 0, 0], y2: null, homed: false, busy: false, connection: "" };
