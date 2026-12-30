on open entries
	set launcher to quoted form of ((POSIX path of (path to me)) & "Contents/Resources/ya")
	do shell script launcher & " desktop open -- " & (quoted form of POSIX path of (item 1 of entries))
end open
