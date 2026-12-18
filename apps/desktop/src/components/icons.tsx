/**
 * The app's icon set: Hugeicons (stroke, rounded), exposed under the names the
 * components already use. Import icons from here, never from an icon package,
 * so the whole app keeps one look and one stroke weight.
 */
import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react";
import type { ReactElement, SVGProps } from "react";
import {
  Activity01Icon, Alert02Icon, AlertCircleIcon, AppWindowIcon, ArrowLeft02Icon, ArrowRight02Icon,
  AudioWave01Icon, Camera01Icon, Tick02Icon, CheckmarkCircle02Icon, ArrowDown01Icon, ArrowRight01Icon,
  Compass01Icon, Copy01Icon, AiChipIcon, ViewIcon, Hold01Icon, WorkHistoryIcon, InformationCircleIcon,
  Key01Icon, KeyboardIcon, DashboardSquare01Icon, BubbleChatIcon, Mic01Icon, ComputerIcon, Moon02Icon,
  Cursor02Icon, CursorPointer01Icon, PauseIcon, PlayIcon, Add01Icon, Radio01Icon, RefreshIcon, ScanEyeIcon,
  Search01Icon, ServerStack01Icon, Shield01Icon, ShieldEnergyIcon, StopIcon, Sun03Icon, CommandLineIcon,
  Delete02Icon, Globe02Icon, Unlink01Icon, Cancel01Icon, CancelCircleIcon,
} from "@hugeicons/core-free-icons";

export type IconProps = Omit<SVGProps<SVGSVGElement>, "ref"> & { size?: number | string; strokeWidth?: number };
export type Icon = (props: IconProps) => ReactElement;

/** One stroke weight everywhere; callers may still pass size, className or strokeWidth. */
const STROKE = 1.6;

function make(icon: IconSvgElement, name: string): Icon {
  const Component = ({ size = 16, strokeWidth = STROKE, ...rest }: IconProps) =>
    <HugeiconsIcon icon={icon} size={size} strokeWidth={strokeWidth} aria-hidden {...rest} />;
  Component.displayName = name;
  return Component;
}

export const Activity = make(Activity01Icon, "Activity");
export const AlertCircle = make(AlertCircleIcon, "AlertCircle");
export const CircleAlert = AlertCircle;
export const AlertTriangle = make(Alert02Icon, "AlertTriangle");
export const AppWindow = make(AppWindowIcon, "AppWindow");
export const ArrowLeft = make(ArrowLeft02Icon, "ArrowLeft");
export const ArrowRight = make(ArrowRight02Icon, "ArrowRight");
export const AudioLines = make(AudioWave01Icon, "AudioLines");
export const Camera = make(Camera01Icon, "Camera");
export const Check = make(Tick02Icon, "Check");
export const CheckCircle2 = make(CheckmarkCircle02Icon, "CheckCircle2");
export const ChevronDown = make(ArrowDown01Icon, "ChevronDown");
export const ChevronRight = make(ArrowRight01Icon, "ChevronRight");
export const Compass = make(Compass01Icon, "Compass");
export const Copy = make(Copy01Icon, "Copy");
export const Cpu = make(AiChipIcon, "Cpu");
export const Eye = make(ViewIcon, "Eye");
export const Hand = make(Hold01Icon, "Hand");
export const Globe = make(Globe02Icon, "Globe");
export const History = make(WorkHistoryIcon, "History");
export const Info = make(InformationCircleIcon, "Info");
export const KeyRound = make(Key01Icon, "KeyRound");
export const Keyboard = make(KeyboardIcon, "Keyboard");
export const LayoutDashboard = make(DashboardSquare01Icon, "LayoutDashboard");
export const MessageCircle = make(BubbleChatIcon, "MessageCircle");
export const Mic = make(Mic01Icon, "Mic");
export const Monitor = make(ComputerIcon, "Monitor");
export const Moon = make(Moon02Icon, "Moon");
export const MousePointer2 = make(Cursor02Icon, "MousePointer2");
export const MousePointerClick = make(CursorPointer01Icon, "MousePointerClick");
export const Pause = make(PauseIcon, "Pause");
export const Play = make(PlayIcon, "Play");
export const Plus = make(Add01Icon, "Plus");
export const Radio = make(Radio01Icon, "Radio");
export const RefreshCw = make(RefreshIcon, "RefreshCw");
export const ScanEye = make(ScanEyeIcon, "ScanEye");
export const Search = make(Search01Icon, "Search");
export const Server = make(ServerStack01Icon, "Server");
export const Shield = make(Shield01Icon, "Shield");
export const ShieldAlert = make(ShieldEnergyIcon, "ShieldAlert");
export const Square = make(StopIcon, "Square");
export const Sun = make(Sun03Icon, "Sun");
export const Terminal = make(CommandLineIcon, "Terminal");
export const Trash2 = make(Delete02Icon, "Trash2");
export const Unplug = make(Unlink01Icon, "Unplug");
export const X = make(Cancel01Icon, "X");
export const XCircle = make(CancelCircleIcon, "XCircle");
