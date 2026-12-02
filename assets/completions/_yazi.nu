# nu-lint-ignore: unused_helper_functions
def "nu-complete yazi" [place: record<command: list<string>>]: nothing -> list<record<value: string, description: string>> {
	^yazi --completion=powershell -- ...$place.command | lines | split column (char tab) value description
}
@complete 'nu-complete yazi'
export extern yazi []
