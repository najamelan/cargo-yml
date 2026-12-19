//! `cargo yml check --staged`: check the manifests in the git index, as they will be committed.
//
use crate::{ import::*, generate, sync::diff, Error, Note };



/// Check every directory with a staged Cargo.yml or Cargo.toml: does the staged Cargo.toml match what
/// the staged Cargo.yml generates? Nothing staged: nothing to report.
//
pub fn check_staged( cwd: &Path ) -> Result< Vec<Note>, Error >
{
	let top   = PathBuf::from( git(cwd, &["rev-parse", "--show-toplevel"])?.trim_end() );
	let files = git( &top, &["diff", "--cached", "--name-only", "-z", "--diff-filter=ACMR"] )?;


	let dirs: BTreeSet<&str> = files

		.split( '\0' )
		.filter_map( |f| match f.rsplit_once('/')
		{
			Some( (dir, "Cargo.yml" | "Cargo.toml") )         => Some( dir ) ,
			None if matches!( f, "Cargo.yml" | "Cargo.toml" ) => Some( ""  ) ,
			_ => None                                                        ,
		})
		.collect();


	let mut notes = Vec::new();


	for dir in dirs
	{
		let path = |name: &str|
		{
			if dir.is_empty() { name.to_string()          }
			else              { format!( "{dir}/{name}" ) }
		};


		// No Cargo.yml in the index: a Cargo.toml that isn't generated.
		//
		let Some(yml) = show( &top, &path("Cargo.yml") )

		else
		{
			continue;
		};


		let yml_path  = top.join( path("Cargo.yml" ) );
		let toml_path = top.join( path("Cargo.toml") );
		let generated = generate( &yml ).map_err( |e| e.in_file( &yml_path ) )?;


		let Some( current ) = show( &top, &path("Cargo.toml") )

		else
		{
			notes.push( Note::Mismatch { toml: toml_path, diff: String::new() } );
			continue;
		};


		let wanted: Option<toml::Table> = generated.toml.parse().ok();
		let staged: Option<toml::Table> = current.parse().ok();

		if wanted != staged
		{
			notes.push( Note::Mismatch
			{
				diff: diff( &generated.toml, &current ) ,
				toml: toml_path                         ,
			});
		}
	}


	Ok( notes )
}



/// A file as it is in the index, `None` when it isn't there.
//
fn show( top: &Path, path: &str ) -> Option<String>
{
	git( top, &["show", &format!( ":{path}" )] ).ok()
}



fn git( dir: &Path, args: &[&str] ) -> Result<String, Error>
{
	let out = Command::new( "git" )

		.current_dir( dir  )
		.args       ( args )
		.output     ()
		.map_err    ( |e| Error::Git( format!("can't run git: {e}") ) )?;


	if !out.status.success()
	{
		return Err( Error::Git(String::from_utf8_lossy(&out.stderr).trim().to_string()) );
	}


	String::from_utf8( out.stdout ).map_err( |e| Error::Git( format!("output isn't UTF-8: {e}") ) )
}
