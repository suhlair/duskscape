Wooting RGB SDK
===============
What:     Wooting's own library for setting the lights of a Wooting keyboard. duskscape. uses it for
          Customize > Music > Keyboard (the keyboard's lights follow the album cover): app\src\wooting.rs.
Version:  1.8.0 (wooting-rgb-sdk64.dll, 64-bit Windows)
From:     https://github.com/WootingKb/wooting-rgb-sdk (its Releases page)
Licence:  Mozilla Public License, v. 2.0 (as stated at the top of wooting-rgb-sdk.h and wooting-usb.h;
          http://mozilla.org/MPL/2.0/). Copyright 2018 Wooting Technologies B.V.

Files:    wooting-rgb-sdk64.dll   the library, unchanged
          wooting-rgb-sdk.h       its functions (duskscape. reads these by name at run time; nothing is compiled in)
          wooting-usb.h           the keyboard's description (WOOTING_USB_META) and the grid's size (6 x 21)

bin\wooting-rgb-sdk64.dll is a copy of the DLL here: duskscape.exe loads it from beside itself, or from this folder.
Without it, or without a Wooting keyboard, the option does nothing. The DLL needs Microsoft's Visual C++ runtime
(VCRUNTIME140.dll), which nearly every Windows PC already has.
