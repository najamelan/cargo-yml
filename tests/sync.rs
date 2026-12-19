//! Regenerating, checking and the walk over workspaces and path dependencies.
//
use
{
	cargo_yml :: { check_staged, run, Mode, Note                                    } ,
	std       :: { fs, path::Path, process::Command, time::{ Duration, SystemTime } } ,
	tempfile  :: { TempDir                                                          } ,
};


fn write( path: &Path, text: &str )
{
	fs::create_dir_all( path.parent().unwrap() ).unwrap();
	fs::write( path, text ).unwrap();
}


/// Set the modification time `secs` seconds in the past.
//
fn age( path: &Path, secs: u64 )
{
	let file = fs::File::options().write( true ).open( path ).unwrap();

	file.set_modified( SystemTime::now() - Duration::from_secs( secs ) ).unwrap();
}


fn krate( dir: &Path, name: &str, extra: &str )
{
	write( &dir.join("Cargo.yml"), &format!("package:\n  name: {name}\n  version: 0.1.0\n{extra}") );
}


fn toml( dir: &Path ) -> String
{
	fs::read_to_string( dir.join("Cargo.toml") ).unwrap()
}


fn generated( notes: &[Note] ) -> usize
{
	notes.iter().filter( |n| matches!( n, Note::Generated(_) ) ).count()
}


#[ test ]
//
fn creates_missing()
{
	let tmp = TempDir::new().unwrap();

	krate( tmp.path(), "a", "" );

	let notes = run( tmp.path(), Mode::Sync ).unwrap();

	assert_eq!( generated(&notes), 1 );

	assert!( toml(tmp.path()).contains("version = \"0.1.0\"") );
}


#[ test ]
//
fn regenerates_when_yml_newer()
{
	let tmp = TempDir::new().unwrap();

	krate( tmp.path(), "a", "" );
	run( tmp.path(), Mode::Sync ).unwrap();
	krate( tmp.path(), "b", "" );
	age( &tmp.path().join("Cargo.toml"), 10 );

	assert_eq!( generated(&run(tmp.path(), Mode::Sync).unwrap()), 1 );
	assert!( toml(tmp.path()).contains("name = \"b\"") );
}


#[ test ]
//
fn nothing_when_up_to_date()
{
	let tmp = TempDir::new().unwrap();

	krate( tmp.path(), "a", "" );
	run( tmp.path(), Mode::Sync ).unwrap();

	assert!( run(tmp.path(), Mode::Sync).unwrap().is_empty() );
}


#[ test ]
//
fn hand_edit_is_kept()
{
	let tmp = TempDir::new().unwrap();

	krate( tmp.path(), "a", "" );
	age  ( &tmp.path().join("Cargo.yml") , 10                                               );
	write( &tmp.path().join("Cargo.toml"), "[package]\nname = \"a\"\nversion = \"0.2.0\"\n" );

	let notes = run( tmp.path(), Mode::Sync ).unwrap();

	assert!( matches!(notes.as_slice(), [Note::HandEdited { .. }]), "{notes:?}" );
	assert!( toml(tmp.path()).contains("0.2.0")                                 );
}



#[ test ]
//
fn other_layout_same_data_is_not_an_edit()
{
	let tmp = TempDir::new().unwrap();

	krate( tmp.path(), "a", "" );
	age( &tmp.path().join("Cargo.yml"), 10 );

	write
	(
		&tmp.path().join("Cargo.toml")                                                        ,
		"# Auto-generated from \"Cargo.yml\"\n[package]\nversion = \"0.1.0\"\nname = \"a\"\n" ,
	);

	assert!( run(tmp.path(), Mode::Sync).unwrap().is_empty() );
}



#[ test ]
//
fn path_dependency_outside()
{
	let tmp       = TempDir::new().unwrap();
	let (a, b, c) = ( tmp.path().join("a"), tmp.path().join("b"), tmp.path().join("c") );

	krate( &a, "a", "dependencies:\n  b: { path: ../b }\n"      );
	krate( &b, "b", "dev-dependencies:\n  c:\n    path: ../c\n" );
	krate( &c, "c", ""                                          );

	assert_eq!( generated(&run(&a, Mode::Sync).unwrap()), 3 );

	assert!( c.join("Cargo.toml").is_file() );
}



#[ test ]
//
fn workspace_from_root_and_member()
{
	let tmp  = TempDir::new().unwrap();
	let root = tmp.path();

	write( &root.join("Cargo.yml"), "workspace:\n  members: [ crates/* ]\n  exclude: [ crates/skip ]\n" );
	krate( &root.join("crates/one" ), "one" , "" );
	krate( &root.join("crates/two" ), "two" , "" );
	krate( &root.join("crates/skip"), "skip", "" );

	assert_eq!( generated(&run(root, Mode::Sync).unwrap()), 3 );

	assert!( !root.join("crates/skip/Cargo.toml").exists() );

	// From a member: the root above it, and through it the other members.
	//
	fs::remove_file( root.join("Cargo.toml"           ) ).unwrap();
	fs::remove_file( root.join("crates/two/Cargo.toml") ).unwrap();

	assert_eq!( generated(&run(&root.join("crates/one"), Mode::Sync).unwrap()), 2 );
}



#[ test ]
//
fn check_mode_writes_nothing()
{
	let tmp = TempDir::new().unwrap();

	krate( tmp.path(), "a", "" );

	let notes = run( tmp.path(), Mode::Check ).unwrap();

	assert!(  matches!(notes.as_slice(), [Note::Mismatch { .. }]) );
	assert!( !tmp.path().join("Cargo.toml").exists()              );
}


#[ test ]
//
fn error_names_file()
{
	let tmp = TempDir::new().unwrap();

	write( &tmp.path().join("Cargo.yml"), "package:\n  name:\n" );

	let err = run( tmp.path(), Mode::Sync ).unwrap_err().to_string();

	assert!( err.contains("Cargo.yml:2:"), "{err}" );
}



fn git( dir: &Path, args: &[&str] )
{
	let ok = Command::new( "git" )

		.current_dir( dir  )
		.args       ( args )
		.env        ( "GIT_CONFIG_GLOBAL", "/dev/null" )
		.env        ( "GIT_CONFIG_SYSTEM", "/dev/null" )
		.output     ()
		.unwrap     ()
		.status
		.success();


	assert!( ok, "git {args:?}" );
}



#[ test ]
//
fn staged()
{
	let tmp = TempDir::new().unwrap();
	let dir = tmp.path();

	git( dir, &["init", "-q"] );

	// Nothing staged: nothing to say.
	//
	assert!( check_staged(dir).unwrap().is_empty() );

	krate( &dir.join("sub"), "a", "" );
	run( &dir.join("sub"), Mode::Sync ).unwrap();

	git( dir, &["add", "sub/Cargo.yml", "sub/Cargo.toml"] );

	assert!( check_staged(dir).unwrap().is_empty() );

	// Cargo.yml changed and staged, Cargo.toml not regenerated.
	//
	krate( &dir.join("sub"), "b", "" );
	git( dir, &["add", "sub/Cargo.yml"] );

	let notes = check_staged(dir).unwrap();

	assert!( matches!(notes.as_slice(), [Note::Mismatch { .. }]), "{notes:?}" );

	// Regenerated in the working tree but not staged: still a mismatch in the index.
	//
	run( &dir.join("sub"), Mode::Sync ).unwrap();

	assert_eq!( check_staged(dir).unwrap().len(), 1 );

	git( dir, &["add", "sub/Cargo.toml"] );

	assert!( check_staged(dir).unwrap().is_empty() );
}
