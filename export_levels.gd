extends SceneTree

func _initialize():
    var level_manager = root.get_node("LevelManager")
    if !level_manager.is_node_ready():
        await level_manager.ready
    print(level_manager.game_levels)
    
    for group in level_manager.game_levels:
        var path := "./levels/"
        DirAccess.make_dir_absolute(path)
        
        var levels = level_manager.game_levels[group]
        for i in len(levels):
            var file_path := "%s%s_%s.txt" % [path, group.to_lower(), i + 1]
            print("Exporting ", file_path)
            
            var file := FileAccess.open(file_path, FileAccess.WRITE)
            _assert(FileAccess.get_open_error() == OK, "Opening file failed")
            
            var level: NewGameLevel = levels[i]
            var level_string := "%s" % level.max_steps
            for j in len(level.level_layout):
                var row := j / level.column_count
                var col := j % level.column_count
                if col == 0:
                    level_string += "\n"
                else:
                    level_string += " "
                var tile_res := level.level_layout[col * level.row_count + row]
                var tile_type := tile_res.number_button_scene.resource_path.get_file().get_basename()
                var tile: String
                match tile_type:
                    "number_button_0":
                        tile = "0"
                    "number_button_1":
                        tile = "1"
                    "number_button_2":
                        tile = "O"
                    "number_button_3":
                        tile = "S%s" % tile_res.max_turns_to_destroy
                    "number_button_4":
                        tile = "L%s" % tile_res.initial_step_count_to_zero
                    _:
                        _assert(false, "Unknown tile type: " + tile_type)
                level_string += tile
            file.store_string(level_string)
            
            file.close()
            _assert(file.get_error() == OK, "Writing file failed")
    
    quit()

func _assert(condition: bool, message: String):
    if !condition:
        push_error("ERROR: " + message)
        OS.alert(message, "Error")
        OS.crash("Assertion failed, exiting...")
