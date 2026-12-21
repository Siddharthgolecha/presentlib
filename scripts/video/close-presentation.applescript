-- Close the one open presentation without saving, only if it is exactly the expected file.
-- usage: osascript close-presentation.applescript <full path of the .pptx>
on run argv
	set wantedPath to item 1 of argv
	tell application "Microsoft PowerPoint"
		if (count presentations) is not 1 then error "refusing: expected exactly one presentation"
		if (full name of presentation 1) is not wantedPath then error "refusing: open presentation is " & (full name of presentation 1)
		close presentation 1 saving no
	end tell
	return "closed " & wantedPath
end run
