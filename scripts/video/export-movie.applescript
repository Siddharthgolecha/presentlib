-- Export a PPTX to video with PowerPoint itself, so Morph, effects and timings render natively.
-- usage: osascript export-movie.applescript <input.pptx> <file name> <output.mp4>
-- Refuses unless PowerPoint has no presentations open, waits up to 90 s for the one it opens to
-- appear, then acts only on that one (checked by name). It does not close it: export-movie.sh
-- closes it once the movie is finished.
on run argv
	set srcPath to item 1 of argv
	set wanted to item 2 of argv
	set dstPath to item 3 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 14400 seconds
			if (count presentations) is not 0 then error "refusing: PowerPoint already has presentations open"
			open (POSIX file srcPath)
			set waited to 0
			repeat while (count presentations) is 0 and waited < 180
				delay 0.5
				set waited to waited + 1
			end repeat
			if (count presentations) is not 1 then error "refusing: expected exactly one presentation"
			set pres to presentation 1
			if (name of pres) is not wanted then error "refusing: the open presentation is not " & wanted
			save pres in (POSIX file dstPath) as save as movie
		end timeout
	end tell
	return "export started: " & dstPath
end run
