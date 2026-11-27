.PHONY: check
check:
	terraform fmt -check -recursive
	terraform -chdir=bootstrap init -backend=false -input=false -lockfile=readonly
	terraform -chdir=bootstrap validate
	terraform -chdir=dev init -backend=false -input=false -lockfile=readonly
	terraform -chdir=dev validate
