The author asks you to create a new effect: `@ID@`.

- The file `@FILE@` already exists and is empty (Studio made it as a placeholder): write the effect into it, and do not create another file. @LOOPS@
- What the author wants:

@DESCRIPTION@

@REFERENCES@

@START@

Reuse the helpers of the `_lib.rs` files in the folders above the new file instead of writing them again, and follow the helper rules of your instructions. When the file is written, run `@INDEX@` and then `@CHECK@`, so that `index.rs` lists the effect and the crate builds. Then call `studio_check` and look at frames with `studio_frames`: fix what is wrong, and say what you made.
