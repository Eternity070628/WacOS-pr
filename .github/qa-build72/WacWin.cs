using System;
using System.Collections.Generic;
using System.Text;
using System.Threading;
using System.Runtime.InteropServices;

public static class WacWin {
    [StructLayout(LayoutKind.Sequential)] public struct Box {
        public int Left, Top, Right, Bottom;
        public int Width { get { return Right-Left; } }
        public int Height { get { return Bottom-Top; } }
        public override string ToString() { return String.Format("{0},{1} {2}x{3}",Left,Top,Width,Height); }
    }
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X,Y; }
    [StructLayout(LayoutKind.Sequential)] public struct Monitor { public int Size; public Box Screen,Work; public uint Flags; }
    public class Window {
        public IntPtr Hwnd; public uint Pid,Dpi; public string Class, Title;
        public bool Visible; public Box Rect, Client; public IntPtr Owner; public int Corner, Border, Styled;
        public override string ToString() { return String.Format("{0:X} pid={1} dpi={2} visible={3} owner={4:X} {5} [{6}] rect={7} client={8} DWM={9}/{10:X8} WacOS={11}", Hwnd.ToInt64(),Pid,Dpi,Visible,Owner.ToInt64(),Class,Title,Rect,Client,Corner,Border,Styled); }
    }
    public delegate bool EnumProc(IntPtr hwnd, IntPtr context);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr context);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box r);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Box r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Point p);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint command);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder b, int n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder b, int n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr GetProp(IntPtr h, string name);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr h, int cmd);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint x,uint y,uint data,IntPtr extra);
    [DllImport("user32.dll")] static extern void keybd_event(byte key,byte scan,uint flags,IntPtr extra);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpi);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h,uint flags);
    [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr monitor,ref Monitor result);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h,uint a,out int value,uint size);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint message,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr insertAfter,int x,int y,int w,int height,uint flags);
    [StructLayout(LayoutKind.Sequential)] struct FlashInfo { public int Size; public IntPtr Hwnd; public uint Flags,Count,Time; }
    [DllImport("user32.dll")] static extern bool FlashWindowEx(ref FlashInfo f);
    public static void Flash(IntPtr h, bool on) {
        var f = new FlashInfo { Size=Marshal.SizeOf(typeof(FlashInfo)), Hwnd=h, Flags=on?3u:0u, Count=on?4u:0u, Time=0 };
        FlashWindowEx(ref f);
    }
    public static void Key(byte key,bool down) { keybd_event(key,0,down?0u:2u,IntPtr.Zero); }
    public static void Tap(byte key) { Key(key,true); Thread.Sleep(45); Key(key,false); }
    public static void Click(int x,int y) {
        SetCursorPos(x,y); Thread.Sleep(80); mouse_event(2,0,0,0,IntPtr.Zero); Thread.Sleep(45); mouse_event(4,0,0,0,IntPtr.Zero);
    }
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr h,uint message,IntPtr wp,IntPtr lp,uint flags,uint timeout,out IntPtr result);
    [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetMenuString(IntPtr menu,uint pos,StringBuilder name,int max,uint flags);
    public static string[] MenuItems(IntPtr h) {
        IntPtr menu;
        SendMessageTimeout(h,0x01E1,IntPtr.Zero,IntPtr.Zero,2,500,out menu);
        if (menu==IntPtr.Zero) return new string[0];
        var names=new List<string>();
        int count=GetMenuItemCount(menu);
        for (uint i=0;i<count;i++) {
            var name=new StringBuilder(512);
            GetMenuString(menu,i,name,name.Capacity,0x400);
            names.Add(name.ToString());
        }
        return names.ToArray();
    }
    public static void RightClick(int x,int y) {
        SetCursorPos(x,y); Thread.Sleep(70); mouse_event(8,0,0,0,IntPtr.Zero); Thread.Sleep(30); mouse_event(16,0,0,0,IntPtr.Zero);
    }
    public static void MoveMouse(int x,int y) { SetCursorPos(x,y); }
    public static void Close(IntPtr h) { PostMessage(h,0x10,IntPtr.Zero,IntPtr.Zero); }
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent,EnumProc callback,IntPtr lp);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    public static Window At(int x,int y) {return Read(WindowFromPoint(new Point{X=x,Y=y}));}
    public static Window[] Children(IntPtr h) {
        var list=new List<Window>();
        EnumChildWindows(h,(child,_)=>{list.Add(Read(child));return true;},IntPtr.Zero);
        return list.ToArray();
    }
    public static void Button(IntPtr h) {PostMessage(h,0x00f5,IntPtr.Zero,IntPtr.Zero);}
    [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr h,out Box box);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h,uint message,IntPtr w,string text);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr h);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
    public static string Region(IntPtr h) {
        Box b;
        return GetWindowRgnBox(h,out b)+"/"+b.ToString();
    }
    public static bool CustomFrame(IntPtr h) {return GetProp(h,"MacJanela")!=IntPtr.Zero;}
    public static bool SelectCombo(IntPtr combo,string wanted) {
        if (SendMessage(combo,0x014D,new IntPtr(-1),wanted).ToInt64()<0) return false;
        int id=GetDlgCtrlID(combo);
        return PostMessage(GetParent(combo),0x0111,new IntPtr((1<<16)|id),combo);
    }
    [StructLayout(LayoutKind.Sequential)] struct CursorState {public int Size, Flags;public IntPtr Icon;public Point Pos;}
    [DllImport("user32.dll")] static extern bool GetCursorInfo(ref CursorState c);
    [DllImport("user32.dll",EntryPoint="SystemParametersInfoW")] static extern bool SystemGet(uint a,uint b,out int c,uint f);
    [DllImport("user32.dll",EntryPoint="SystemParametersInfoW")] static extern bool SystemSet(uint a,uint b,IntPtr c,uint f);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern uint RegisterWindowMessage(string v);
    [DllImport("user32.dll")] public static extern short GetKeyState(int key);
    public static Window RootAt(int x,int y) {return Read(GetAncestor(WindowFromPoint(new Point{X=x,Y=y}),2));}
    public static int GetMouseVanish() {int v;return SystemGet(0x1020,0,out v,0)?v:-1;}
    public static bool SetMouseVanish(bool v) {return SystemSet(0x1021,0,v?new IntPtr(1):IntPtr.Zero,2);}
    public static int CursorFlags() {
        var state=new CursorState{Size=Marshal.SizeOf(typeof(CursorState))};return GetCursorInfo(ref state)?state.Flags:-1;
    }
    public static string KeyTrace(IntPtr window,int x,int y,byte key) {
        if (!Focus(window)) return "foreground-unavailable";
        Click(x,y); MoveMouse(x+17,y+2); Thread.Sleep(160);
        var initial=CursorFlags();
        var hidden=0;var visible=0;var other=0;var near=new List<string>();
        var sw=System.Diagnostics.Stopwatch.StartNew();
        int last=initial;int sent=0;
        while (sw.ElapsedMilliseconds<1150) {
            var now=(int)sw.ElapsedMilliseconds;
            if (sent<4 && now>(70+sent*220)) {Key(key,true); Key(key,false); sent++;}
            var flags=CursorFlags();
            if (flags==0) hidden++; else if ((flags&1)!=0) visible++; else other++;
            if (flags!=last) {near.Add(now+":"+flags.ToString());last=flags;}
            Thread.Sleep(4);
        }
        MoveMouse(x+41,y+5); Thread.Sleep(150);
        return "focus=" + (GetForegroundWindow()==window) + " key="+key+" initial="+initial+" hidden="+hidden+" shown="+visible+" other="+other+" afterMouse="+CursorFlags()+" events="+String.Join(",",near);
    }
    public static long DockIcon(IntPtr dock,IntPtr app) {
        IntPtr result;
        var ok=SendMessageTimeout(dock,RegisterWindowMessage("ShellDockTesteIcone"),app,IntPtr.Zero,2,1200,out result);
        return ok==IntPtr.Zero ? -2 : result.ToInt64();
    }
    public static void Command(IntPtr h,int command) {PostMessage(h,(uint)command,IntPtr.Zero,IntPtr.Zero);}
    public static bool Focus(IntPtr h) {
        if (h==IntPtr.Zero) return false;
        ShowWindowAsync(h,5);
        if (GetForegroundWindow()==h) return true;
        Tap(18);
        SetForegroundWindow(h);
        Thread.Sleep(250);
        return GetForegroundWindow()==h;
    }
    public static Monitor Screen(IntPtr h) {
        Monitor m = new Monitor {Size=Marshal.SizeOf(typeof(Monitor))};
        GetMonitorInfo(MonitorFromWindow(h,2),ref m);
        return m;
    }
    public static Window Read(IntPtr h) {
        var cls=new StringBuilder(260); var title=new StringBuilder(1024);
        GetClassName(h,cls,cls.Capacity); GetWindowText(h,title,title.Capacity);
        uint p; GetWindowThreadProcessId(h,out p);
        Box rect,client; GetWindowRect(h,out rect); GetClientRect(h,out client);
        var origin = new Point(); ClientToScreen(h,ref origin);
        client.Left+=origin.X; client.Top+=origin.Y; client.Right+=origin.X; client.Bottom+=origin.Y;
        int corner,border;
        if (DwmGetWindowAttribute(h,33,out corner,4)!=0) corner=-1;
        if (DwmGetWindowAttribute(h,34,out border,4)!=0) border=-1;
        return new Window {Hwnd=h,Pid=p,Dpi=GetDpiForWindow(h),Class=cls.ToString(),Title=title.ToString(),Visible=IsWindowVisible(h),Rect=rect,Client=client,Owner=GetWindow(h,4),Corner=corner,Border=border,Styled=GetProp(h,"MacJanelaCanto").ToInt32()};
    }
    public static Window[] All() {
        var lst=new List<Window>();
        EnumWindows((h,_)=>{lst.Add(Read(h));return true;},IntPtr.Zero);
        return lst.ToArray();
    }
}
