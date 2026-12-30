//! Umobi Core: all core and main apps of Umodo in one process.

umobi::app!(umobi::Which::whole("Umobi Core", vec![umodo_mindoo::app, umodo_drawdoo::app, umodo_tracker::app, umodo_mofoods::app, umodo_calendar::app, umodo_training::app]));
